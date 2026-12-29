#include <string.h>

#include "quantum.h"
#include "raw_hid.h"
#include "transactions.h"
#include "hardware/flash.h"
#include "hardware/sync.h"
#include "screens.h"
#include "glcdfont.c"

#define STORE_OFFSET 0x80000
#define FRAMES_OFFSET (STORE_OFFSET + FLASH_SECTOR_SIZE)
#define FRAMES_PER_SECTOR (FLASH_SECTOR_SIZE / SCREENS_FRAME_BYTES)
#define SETTINGS_OFFSET 0xA8000
#define SETTINGS_MAGIC 0x334B4D53
#define STORE_MAGIC 0x314B4D53
#define LIVE_TIMEOUT 2000
#define VALUE_TIMEOUT 90000
#define TYPING_TIMEOUT 1000
#define FOLLOW_TIMEOUT 10000
#define GLYPH_WIDTH 6
#define TEXT_LEFT 1
#define UNSET_SLEEP 0xFFFF
#define MIN_RATE 1
#define MAX_RATE 30

typedef struct __attribute__((packed)) {
    uint8_t operation;
    uint8_t argument;
    union {
        uint8_t bytes[SCREENS_CHUNK_BYTES];
        struct __attribute__((packed)) {
            uint16_t frames;
            uint8_t  rate;
            uint32_t checksum;
        };
    };
} request_t;

typedef struct __attribute__((packed)) {
    uint8_t  result;
    uint8_t  version;
    uint16_t frames;
    uint8_t  rate;
    uint16_t received;
    uint16_t expected;
    uint8_t  expected_rate;
    uint32_t checksum;
} status_t;

typedef struct {
    uint32_t magic;
    uint32_t frames;
    uint32_t rate;
    uint32_t checksum;
} store_t;

typedef struct __attribute__((packed)) {
    uint8_t  motion;
    uint8_t  cells[SCREENS_ROWS][SCREENS_COLUMNS];
    char     layer_names[SCREENS_LAYER_NAMES][SCREENS_COLUMNS];
    uint16_t sleep_seconds;
    uint8_t  brightness;
    uint8_t  flags;
} settings_t;

typedef struct {
    uint32_t   magic;
    uint32_t   checksum;
    settings_t content;
} settings_store_t;

typedef struct {
    char     text[SCREENS_COLUMNS];
    uint32_t since;
    bool     known;
} value_t;

_Static_assert(sizeof(request_t) <= RPC_M2S_BUFFER_SIZE, "request does not fit the split link");
_Static_assert(sizeof(status_t) <= RPC_S2M_BUFFER_SIZE, "status does not fit the split link");
_Static_assert(sizeof(settings_t) <= SCREENS_FRAME_BYTES, "settings do not fit the upload buffer");
_Static_assert(sizeof(settings_store_t) <= FLASH_PAGE_SIZE, "settings do not fit one flash page");
_Static_assert(FRAMES_OFFSET + SCREENS_MAX_FRAMES * SCREENS_FRAME_BYTES <= SETTINGS_OFFSET, "settings overlap the frames");
_Static_assert(SCREENS_FRAME_BYTES % FLASH_PAGE_SIZE == 0, "frames must fill whole flash pages");

static uint8_t           incoming[SCREENS_FRAME_BYTES];
static uint8_t           live[SCREENS_FRAME_BYTES];
static uint8_t           page[FLASH_PAGE_SIZE];
static volatile bool     live_active;
static volatile uint32_t live_since;
static volatile bool     pending;
static volatile uint8_t  last_result;
static request_t         job;
static uint16_t          upload_frames;
static uint8_t           upload_rate;
static uint16_t          upload_next;
static uint8_t           canvas[SCREENS_FRAME_BYTES];
static value_t           values[SCREENS_VALUES];
static uint8_t           followed_layer;
static uint32_t          followed_since;
static uint32_t          reactive_frame;
static uint32_t          last_idle_seen;
static uint32_t          wpm_accum;
static uint32_t          wpm_last_tick;
static uint8_t           applied_brightness;
static bool              applied_invert;

static const store_t *store(void) {
    return (const store_t *)(XIP_BASE + STORE_OFFSET);
}

static const uint8_t *stored_frame(uint32_t index) {
    return (const uint8_t *)(XIP_BASE + FRAMES_OFFSET + index * SCREENS_FRAME_BYTES);
}

static const settings_store_t *settings(void) {
    return (const settings_store_t *)(XIP_BASE + SETTINGS_OFFSET);
}

static bool has_settings(void) {
    return settings()->magic == SETTINGS_MAGIC;
}

static bool has_text(void) {
    if (!has_settings()) {
        return false;
    }
    for (uint8_t row = 0; row < SCREENS_ROWS; row++) {
        for (uint8_t column = 0; column < SCREENS_COLUMNS; column++) {
            if (settings()->content.cells[row][column]) {
                return true;
            }
        }
    }
    return false;
}

static bool has_animation(void) {
    return store()->magic == STORE_MAGIC && store()->frames > 0 && store()->frames <= SCREENS_MAX_FRAMES && store()->rate >= MIN_RATE && store()->rate <= MAX_RATE;
}

static void erase_sector(uint32_t offset) {
    uint32_t interrupts = save_and_disable_interrupts();
    flash_range_erase(offset, FLASH_SECTOR_SIZE);
    restore_interrupts(interrupts);
}

static void write_pages(uint32_t offset, const uint8_t *data, size_t length) {
    uint32_t interrupts = save_and_disable_interrupts();
    flash_range_program(offset, data, length);
    restore_interrupts(interrupts);
}

static uint32_t checksum(const uint8_t *data, uint32_t length) {
    uint32_t value = 0xFFFFFFFF;
    for (uint32_t index = 0; index < length; index++) {
        value ^= data[index];
        for (uint8_t bit = 0; bit < 8; bit++) {
            value = (value >> 1) ^ (0xEDB88320 & -(value & 1));
        }
    }
    return ~value;
}

static uint8_t begin_upload(void) {
    upload_frames = 0;
    if (job.frames == 0 || job.frames > SCREENS_MAX_FRAMES || job.rate < MIN_RATE || job.rate > MAX_RATE) {
        return SCREENS_REJECTED;
    }
    erase_sector(STORE_OFFSET);
    upload_frames = job.frames;
    upload_rate   = job.rate;
    upload_next   = 0;
    return SCREENS_DONE;
}

static uint8_t store_frame(void) {
    if (job.frames != upload_next || upload_next >= upload_frames) {
        return SCREENS_REJECTED;
    }
    uint32_t offset = FRAMES_OFFSET + (uint32_t)upload_next * SCREENS_FRAME_BYTES;
    if (upload_next % FRAMES_PER_SECTOR == 0) {
        erase_sector(offset);
    }
    write_pages(offset, incoming, SCREENS_FRAME_BYTES);
    if (memcmp(stored_frame(upload_next), incoming, SCREENS_FRAME_BYTES) != 0) {
        return SCREENS_CORRUPTED;
    }
    upload_next++;
    return SCREENS_DONE;
}

static uint8_t finish_upload(void) {
    if (upload_frames == 0 || upload_next != upload_frames) {
        return SCREENS_REJECTED;
    }
    if (checksum(stored_frame(0), upload_frames * SCREENS_FRAME_BYTES) != job.checksum) {
        return SCREENS_CORRUPTED;
    }
    store_t header = {.magic = STORE_MAGIC, .frames = upload_frames, .rate = upload_rate, .checksum = job.checksum};
    memset(page, 0xFF, sizeof(page));
    memcpy(page, &header, sizeof(header));
    write_pages(STORE_OFFSET, page, sizeof(page));
    upload_frames = 0;
    return has_animation() ? SCREENS_DONE : SCREENS_CORRUPTED;
}

static uint8_t erase_animation(void) {
    upload_frames = 0;
    erase_sector(STORE_OFFSET);
    return SCREENS_DONE;
}

static uint8_t save_settings(void) {
    if (checksum(incoming, sizeof(settings_t)) != job.checksum) {
        return SCREENS_CORRUPTED;
    }
    if (has_settings() && memcmp(&settings()->content, incoming, sizeof(settings_t)) == 0) {
        return SCREENS_DONE;
    }
    settings_store_t saved = {.magic = SETTINGS_MAGIC, .checksum = job.checksum};
    memcpy(&saved.content, incoming, sizeof(saved.content));
    memset(page, 0xFF, sizeof(page));
    memcpy(page, &saved, sizeof(saved));
    erase_sector(SETTINGS_OFFSET);
    write_pages(SETTINGS_OFFSET, page, sizeof(page));
    return memcmp(settings(), page, sizeof(saved)) == 0 ? SCREENS_DONE : SCREENS_CORRUPTED;
}

static uint8_t keep_value(const request_t *request) {
    if (request->argument >= SCREENS_VALUES) {
        return SCREENS_REJECTED;
    }
    value_t *value = &values[request->argument];
    memcpy(value->text, request->bytes, sizeof(value->text));
    value->since = timer_read32();
    value->known = true;
    return SCREENS_DONE;
}

static uint8_t run_job(void) {
    switch (job.operation) {
        case SCREENS_BEGIN:
            return begin_upload();
        case SCREENS_STORE:
            return store_frame();
        case SCREENS_FINISH:
            return finish_upload();
        case SCREENS_ERASE:
            return erase_animation();
        case SCREENS_SETTINGS:
            return save_settings();
        default:
            return SCREENS_REJECTED;
    }
}

static uint8_t receive_chunk(const request_t *request) {
    uint32_t start = (uint32_t)request->argument * SCREENS_CHUNK_BYTES;
    if (start >= SCREENS_FRAME_BYTES) {
        return SCREENS_REJECTED;
    }
    memcpy(incoming + start, request->bytes, MIN(SCREENS_CHUNK_BYTES, SCREENS_FRAME_BYTES - start));
    return SCREENS_DONE;
}

static uint8_t accept(const request_t *request) {
    if (request->operation == SCREENS_INFO) {
        return pending ? SCREENS_BUSY : last_result;
    }
    if (pending) {
        return SCREENS_BUSY;
    }
    switch (request->operation) {
        case SCREENS_CHUNK:
            return receive_chunk(request);
        case SCREENS_SHOW:
            memcpy(live, incoming, sizeof(live));
            live_since  = timer_read32();
            live_active = true;
            return SCREENS_DONE;
        case SCREENS_ANIMATION:
            return SCREENS_DONE;
        case SCREENS_VALUE:
            return keep_value(request);
        case SCREENS_BEGIN:
        case SCREENS_STORE:
        case SCREENS_FINISH:
        case SCREENS_ERASE:
        case SCREENS_SETTINGS:
            job = *request;
            live_active = false;
            __asm__ volatile("" ::: "memory");
            pending = true;
            return SCREENS_BUSY;
        default:
            return SCREENS_REJECTED;
    }
}

static uint32_t kept_checksum(uint8_t operation) {
    if (operation == SCREENS_ANIMATION) {
        return has_animation() ? store()->checksum : 0;
    }
    return has_settings() ? settings()->checksum : 0;
}

static void answer(const request_t *request, status_t *status) {
    status->result        = accept(request);
    status->version       = SCREENS_VERSION;
    status->frames        = has_animation() ? store()->frames : 0;
    status->rate          = has_animation() ? store()->rate : 0;
    status->received      = upload_frames ? upload_next : 0;
    status->expected      = upload_frames;
    status->expected_rate = upload_frames ? upload_rate : 0;
    status->checksum      = kept_checksum(request->operation);
}

static void answer_other_half(uint8_t request_size, const void *request, uint8_t status_size, void *status) {
    if (request_size == sizeof(request_t) && status_size == sizeof(status_t)) {
        request_t copy;
        status_t  reply;
        memcpy(&copy, request, sizeof(copy));
        answer(&copy, &reply);
        memcpy(status, &reply, sizeof(reply));
    }
}

static uint8_t follow(uint8_t layer) {
    if (layer >= SCREENS_LAYER_NAMES) {
        return SCREENS_REJECTED;
    }
    followed_since = timer_read32();
    if (layer == followed_layer) {
        return SCREENS_DONE;
    }
    if (followed_layer) {
        layer_off(followed_layer);
    }
    if (layer) {
        layer_on(layer);
    }
    followed_layer = layer;
    return SCREENS_DONE;
}

void raw_hid_receive_kb(uint8_t *data, uint8_t length) {
    if (data[0] != SCREENS_COMMAND || length < 3 + SCREENS_CHUNK_BYTES) {
        data[0] = 0xFF;
        return;
    }
    bool      right   = data[2] & 0x80;
    request_t request = {.operation = data[1], .argument = data[2] & 0x7F};
    status_t  status  = {.result = SCREENS_UNREACHABLE};
    memcpy(request.bytes, data + 3, SCREENS_CHUNK_BYTES);
    if (request.operation == SCREENS_FOLLOW) {
        status.result  = follow(request.argument);
        status.version = SCREENS_VERSION;
    } else if (right != is_keyboard_left()) {
        answer(&request, &status);
    } else if (!transaction_rpc_exec(SCREENS_RELAY, sizeof(request), &request, sizeof(status), &status)) {
        memset(&status, 0, sizeof(status));
        status.result = SCREENS_UNREACHABLE;
    }
    memset(data + 3, 0, length - 3);
    memcpy(data + 3, &status, sizeof(status));
}

void screens_init(void) {
    transaction_register_rpc(SCREENS_RELAY, answer_other_half);
}

void screens_task(void) {
    if (pending) {
        last_result = run_job();
        __asm__ volatile("" ::: "memory");
        pending = false;
    }
    if (followed_layer && timer_elapsed32(followed_since) > FOLLOW_TIMEOUT) {
        follow(0);
    }
    if (live_active && timer_elapsed32(live_since) > LIVE_TIMEOUT) {
        live_active = false;
    }
}

oled_rotation_t oled_init_user(oled_rotation_t rotation) {
    return OLED_ROTATION_270;
}

static void apply_display_options(void) {
    uint8_t brightness = has_settings() && settings()->content.brightness ? settings()->content.brightness : 255;
    bool    invert     = has_settings() && (settings()->content.flags & SCREENS_FLAG_INVERT) != 0;
    if (brightness != applied_brightness) {
        oled_set_brightness(brightness);
        applied_brightness = brightness;
    }
    if (invert != applied_invert) {
        oled_invert(invert);
        applied_invert = invert;
    }
}

static void draw(const uint8_t *frame) {
    oled_on();
    apply_display_options();
    if (has_settings() && (settings()->content.flags & SCREENS_FLAG_BURN_IN) != 0 && ((sync_timer_read32() / 60000) & 1)) {
        uint8_t shifted[SCREENS_FRAME_BYTES];
        for (uint16_t i = 0; i < SCREENS_FRAME_BYTES; i++) {
            shifted[i] = (uint8_t)(frame[i] << 1);
        }
        oled_write_raw((const char *)shifted, SCREENS_FRAME_BYTES);
        return;
    }
    oled_write_raw((const char *)frame, SCREENS_FRAME_BYTES);
}

static bool field_text(uint8_t field, char *text) {
    memset(text, ' ', SCREENS_COLUMNS);
    if (field == SCREENS_LAYER) {
        uint8_t layer = get_highest_layer(layer_state);
        if (layer >= SCREENS_LAYER_NAMES) {
            return false;
        }
        memcpy(text, settings()->content.layer_names[layer], SCREENS_COLUMNS);
        return true;
    }
    if (field == SCREENS_CAPS) {
        memcpy(text, "CAPS", 4);
        return host_keyboard_led_state().caps_lock;
    }
    if (field == SCREENS_MODS) {
        uint8_t mods = get_mods();
        text[0]      = (mods & MOD_MASK_GUI) ? 'G' : '.';
        text[1]      = (mods & MOD_MASK_ALT) ? 'A' : '.';
        text[2]      = (mods & MOD_MASK_CTRL) ? 'C' : '.';
        text[3]      = (mods & MOD_MASK_SHIFT) ? 'S' : '.';
        text[4]      = ' ';
        return mods != 0;
    }
    if (field == SCREENS_WPM) {
        uint8_t speed = get_current_wpm();
        for (int8_t column = 2; column >= 0; column--) {
            text[column] = speed || column == 2 ? '0' + speed % 10 : ' ';
            speed /= 10;
        }
        return true;
    }
    uint8_t slot = field - SCREENS_FIRST_VALUE;
    if (field < SCREENS_FIRST_VALUE || slot >= SCREENS_VALUES) {
        return false;
    }
    if (values[slot].known && timer_elapsed32(values[slot].since) > VALUE_TIMEOUT) {
        values[slot].known = false;
    }
    if (values[slot].known) {
        memcpy(text, values[slot].text, SCREENS_COLUMNS);
    } else {
        memset(text, '-', SCREENS_COLUMNS);
    }
    return true;
}

static void write_glyph(uint8_t row, uint8_t column, uint8_t letter) {
    uint8_t *target = canvas + row * SCREENS_WIDTH + TEXT_LEFT + column * GLYPH_WIDTH;
    if (letter < ' ' || letter > '~') {
        letter = ' ';
    }
    memcpy_P(target, font + letter * GLYPH_WIDTH, GLYPH_WIDTH);
}

static void write_text(void) {
    for (uint8_t row = 0; row < SCREENS_ROWS; row++) {
        const uint8_t *cells = settings()->content.cells[row];
        char           text[SCREENS_COLUMNS];
        uint8_t        first   = 0;
        bool           visible = false;
        for (uint8_t column = 0; column < SCREENS_COLUMNS; column++) {
            uint8_t cell = cells[column];
            if (cell >= 0x80 && (column == 0 || cells[column - 1] != cell)) {
                first   = column;
                visible = field_text(cell, text);
            }
            if (cell >= 0x80 && visible) {
                write_glyph(row, column, text[column - first]);
            } else if (cell > 0 && cell < 0x80) {
                write_glyph(row, column, cell);
            }
        }
    }
}

static uint32_t current_frame(void) {
    uint8_t motion = has_settings() ? settings()->content.motion : SCREENS_ALWAYS;
    if (motion == SCREENS_TYPING && last_input_activity_elapsed() > TYPING_TIMEOUT) {
        return 0;
    }
    if (motion == SCREENS_REACTIVE) {
        uint32_t idle = last_input_activity_elapsed();
        if (idle < last_idle_seen) {
            reactive_frame = (reactive_frame + 1) % store()->frames;
        }
        last_idle_seen = idle;
        return reactive_frame % store()->frames;
    }
    if (motion == SCREENS_WPM_SPEED) {
        uint32_t now = sync_timer_read32();
        if (wpm_last_tick == 0) {
            wpm_last_tick = now;
        }
        uint32_t dt = now - wpm_last_tick;
        wpm_last_tick = now;
        uint32_t wpm = get_current_wpm();
        uint32_t scale = 25 + (wpm > 120 ? 120 : wpm) * 2;
        wpm_accum += dt * store()->rate * scale / 100;
        return (wpm_accum / 1000) % store()->frames;
    }
    uint64_t elapsed = (uint64_t)sync_timer_read32() * store()->rate / 1000;
    return elapsed % store()->frames;
}

static bool is_asleep(void) {
    uint32_t seconds = has_settings() ? settings()->content.sleep_seconds : SCREENS_DEFAULT_SLEEP;
    if (seconds == UNSET_SLEEP) {
        seconds = SCREENS_DEFAULT_SLEEP;
    }
    return seconds != SCREENS_NEVER_SLEEP && last_input_activity_elapsed() > seconds * 1000;
}

bool oled_task_user(void) {
    static bool drawing;
    if (live_active) {
        drawing = true;
        draw(live);
        return false;
    }
    if (is_asleep()) {
        oled_off();
        return false;
    }
    if (!pending && upload_frames == 0 && (has_animation() || has_text())) {
        drawing = true;
        if (has_animation()) {
            memcpy(canvas, stored_frame(current_frame()), sizeof(canvas));
        } else {
            memset(canvas, 0, sizeof(canvas));
        }
        if (has_settings()) {
            write_text();
        }
        draw(canvas);
        return false;
    }
    if (drawing) {
        drawing = false;
        oled_clear();
    }
    oled_on();
    if (is_keyboard_master()) {
        return true;
    }
    oled_write_ln_P(PSTR("Mono"), false);
    oled_write_ln_P(PSTR("Keys"), false);
    return false;
}
