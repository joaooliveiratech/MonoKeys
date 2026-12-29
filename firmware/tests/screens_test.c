#include <assert.h>
#include <stdio.h>
#include <string.h>

#include "../keymap/screens.h"

typedef void (*slave_callback_t)(uint8_t, const void *, uint8_t, void *);

bool             interrupts_enabled = true;
bool             cable_connected    = true;
slave_callback_t other_half;
static uint32_t  now  = 1000;
static uint32_t  idle = 0;

typedef struct {
    uint8_t pixels[512];
    char    text[32];
    bool    lit;
    uint8_t brightness;
    bool    inverted;
} display_t;

extern display_t left_display, right_display;

void             left_screens_init(void);
void             left_screens_task(void);
bool             left_oled_task_user(void);
void             left_raw_hid_receive_kb(uint8_t *data, uint8_t length);
void             right_screens_init(void);
void             right_screens_task(void);
bool             right_oled_task_user(void);

typedef struct {
    bool caps_lock;
} led_t;

uint32_t       layer_state;
static uint8_t layer;
static uint8_t speed;
static uint8_t mods;
static led_t   leds;

void layer_on(uint8_t index) {
    layer_state |= 1u << index;
}

void layer_off(uint8_t index) {
    layer_state &= ~(1u << index);
}

uint8_t get_highest_layer(uint32_t state) {
    return layer;
}

led_t host_keyboard_led_state(void) {
    return leds;
}

uint8_t get_current_wpm(void) {
    return speed;
}

uint8_t get_mods(void) {
    return mods;
}

uint32_t timer_read32(void) {
    return now;
}

uint32_t timer_elapsed32(uint32_t since) {
    return now - since;
}

uint32_t sync_timer_read32(void) {
    return now;
}

uint32_t last_input_activity_elapsed(void) {
    return idle;
}

uint32_t save_and_disable_interrupts(void) {
    interrupts_enabled = false;
    return 1;
}

void restore_interrupts(uint32_t state) {
    interrupts_enabled = state;
}

static uint8_t reply[32];

static uint8_t send(uint8_t operation, bool right, uint8_t argument, const void *payload, size_t length) {
    memset(reply, 0, sizeof(reply));
    reply[0] = SCREENS_COMMAND;
    reply[1] = operation;
    reply[2] = argument | (right ? 0x80 : 0);
    if (length) {
        memcpy(reply + 3, payload, length);
    }
    left_raw_hid_receive_kb(reply, sizeof(reply));
    assert(reply[0] == SCREENS_COMMAND && reply[1] == operation);
    return reply[3];
}

static void step(void) {
    left_screens_task();
    right_screens_task();
    left_oled_task_user();
    right_oled_task_user();
}

static uint8_t run(uint8_t operation, bool right, uint16_t frames, uint8_t rate, uint32_t checksum) {
    uint8_t payload[7];
    memcpy(payload, &frames, 2);
    payload[2] = rate;
    memcpy(payload + 3, &checksum, 4);
    uint8_t result = send(operation, right, 0, payload, sizeof(payload));
    if (result != SCREENS_BUSY) {
        return result;
    }
    assert(send(SCREENS_INFO, right, 0, NULL, 0) == SCREENS_BUSY);
    step();
    return send(SCREENS_INFO, right, 0, NULL, 0);
}

static uint8_t pixel(uint32_t frame, uint32_t index, uint8_t seed) {
    return (uint8_t)(frame * 31 + index * 7 + seed);
}

static void send_frame(bool right, uint32_t frame, uint8_t seed) {
    uint8_t bytes[SCREENS_FRAME_BYTES + SCREENS_CHUNK_BYTES] = {0};
    for (uint32_t index = 0; index < SCREENS_FRAME_BYTES; index++) {
        bytes[index] = pixel(frame, index, seed);
    }
    for (uint8_t chunk = 0; chunk * SCREENS_CHUNK_BYTES < SCREENS_FRAME_BYTES; chunk++) {
        assert(send(SCREENS_CHUNK, right, chunk, bytes + chunk * SCREENS_CHUNK_BYTES, SCREENS_CHUNK_BYTES) == SCREENS_DONE);
    }
}

static uint32_t checksum(uint32_t frames, uint8_t seed) {
    uint32_t value = 0xFFFFFFFF;
    for (uint32_t frame = 0; frame < frames; frame++) {
        for (uint32_t index = 0; index < SCREENS_FRAME_BYTES; index++) {
            value ^= pixel(frame, index, seed);
            for (int bit = 0; bit < 8; bit++) {
                value = value & 1 ? (value >> 1) ^ 0xEDB88320 : value >> 1;
            }
        }
    }
    return ~value;
}

static void shows(const display_t *display, uint32_t frame, uint8_t seed) {
    assert(display->lit);
    for (uint32_t index = 0; index < SCREENS_FRAME_BYTES; index++) {
        assert(display->pixels[index] == pixel(frame, index, seed));
    }
}

static void upload(bool right, uint16_t frames, uint8_t rate, uint8_t seed) {
    assert(run(SCREENS_BEGIN, right, frames, rate, 0) == SCREENS_DONE);
    for (uint16_t frame = 0; frame < frames; frame++) {
        send_frame(right, frame, seed);
        assert(run(SCREENS_STORE, right, frame, 0, 0) == SCREENS_DONE);
        assert((reply[8] | reply[9] << 8) == frame + 1);
    }
    assert(run(SCREENS_FINISH, right, 0, 0, checksum(frames, seed)) == SCREENS_DONE);
    assert(reply[4] == SCREENS_VERSION && (reply[5] | reply[6] << 8) == frames && reply[7] == rate);
}

static void starts_with_text(void) {
    assert(left_oled_task_user());
    assert(!right_oled_task_user());
    assert(strcmp(right_display.text, "MonoKeys") == 0);
}

static void live_frames_reach_each_half_and_expire(void) {
    send_frame(false, 1, 5);
    send_frame(true, 2, 9);
    assert(send(SCREENS_SHOW, false, 0, NULL, 0) == SCREENS_DONE);
    assert(send(SCREENS_SHOW, true, 0, NULL, 0) == SCREENS_DONE);
    step();
    shows(&left_display, 1, 5);
    shows(&right_display, 2, 9);
    now += 2001;
    step();
    assert(left_oled_task_user());
}

static void stored_animations_play_in_step(void) {
    upload(false, 300, 15, 3);
    upload(true, 20, 15, 77);
    for (uint32_t second = 0; second < 45; second++) {
        now += 1000;
        step();
        uint64_t position = (uint64_t)now * 15 / 1000;
        shows(&left_display, position % 300, 3);
        shows(&right_display, position % 20, 77);
    }
}

static void damaged_or_incomplete_uploads_never_play(void) {
    assert(run(SCREENS_BEGIN, true, 2, 10, 0) == SCREENS_DONE);
    send_frame(true, 0, 1);
    assert(run(SCREENS_STORE, true, 1, 0, 0) == SCREENS_REJECTED);
    assert(run(SCREENS_STORE, true, 0, 0, 0) == SCREENS_DONE);
    assert(run(SCREENS_FINISH, true, 0, 0, 0) == SCREENS_REJECTED);
    send_frame(true, 1, 1);
    assert(run(SCREENS_STORE, true, 1, 0, 0) == SCREENS_DONE);
    assert(run(SCREENS_FINISH, true, 0, 0, checksum(2, 1) ^ 1) == SCREENS_CORRUPTED);
    assert(reply[5] == 0 && reply[6] == 0);
    assert(run(SCREENS_BEGIN, true, 0, 10, 0) == SCREENS_REJECTED);
    assert(run(SCREENS_BEGIN, true, 301, 10, 0) == SCREENS_REJECTED);
    assert(run(SCREENS_BEGIN, true, 5, 0, 0) == SCREENS_REJECTED);
    assert(send(SCREENS_CHUNK, true, 19, NULL, 0) == SCREENS_REJECTED);
    assert(send(99, true, 0, NULL, 0) == SCREENS_REJECTED);
}

static void idle_keyboards_turn_the_screens_off(void) {
    idle = 300001;
    step();
    assert(!left_display.lit && !right_display.lit);
    idle = 0;
    step();
    assert(left_display.lit && right_display.lit);
}

static void a_missing_half_is_reported(void) {
    cable_connected = false;
    assert(send(SCREENS_INFO, true, 0, NULL, 0) == SCREENS_UNREACHABLE);
    assert(send(SCREENS_INFO, false, 0, NULL, 0) == SCREENS_DONE);
    cable_connected = true;
}

static void erasing_returns_to_text(void) {
    assert(run(SCREENS_ERASE, false, 0, 0, 0) == SCREENS_DONE);
    step();
    assert(left_oled_task_user());
}

static void write_settings_full(bool right, uint8_t motion, const uint8_t *cells, uint16_t seconds, uint8_t brightness, uint8_t flags) {
    uint8_t bytes[SCREENS_CHUNK_BYTES * 6] = {motion};
    memcpy(bytes + 1, cells, 80);
    memcpy(bytes + 81, "BASE CODE NAV  SYM  ", 20);
    memcpy(bytes + 81 + 75, "CODE ", 5);
    memcpy(bytes + 161, &seconds, 2);
    bytes[163] = brightness;
    bytes[164] = flags;
    for (uint8_t chunk = 0; chunk < 6; chunk++) {
        assert(send(SCREENS_CHUNK, right, chunk, bytes + chunk * SCREENS_CHUNK_BYTES, SCREENS_CHUNK_BYTES) == SCREENS_DONE);
    }
    uint32_t value = 0xFFFFFFFF;
    for (uint32_t index = 0; index < 165; index++) {
        value ^= bytes[index];
        for (int bit = 0; bit < 8; bit++) {
            value = value & 1 ? (value >> 1) ^ 0xEDB88320 : value >> 1;
        }
    }
    assert(run(SCREENS_SETTINGS, right, 0, 0, ~value ^ 1) == SCREENS_CORRUPTED);
    assert(run(SCREENS_SETTINGS, right, 0, 0, ~value) == SCREENS_DONE);
    uint32_t kept;
    memcpy(&kept, reply + 13, 4);
    assert(kept == ~value);
}

static void write_settings_asleep_after(bool right, uint8_t motion, const uint8_t *cells, uint16_t seconds) {
    write_settings_full(right, motion, cells, seconds, 255, 0);
}

static void write_settings(bool right, uint8_t motion, const uint8_t *cells) {
    write_settings_asleep_after(right, motion, cells, 300);
}

static void each_half_sleeps_after_the_chosen_time(void) {
    uint8_t cells[80] = {0};
    write_settings_asleep_after(false, SCREENS_ALWAYS, cells, 15);
    write_settings_asleep_after(true, SCREENS_ALWAYS, cells, 0);
    idle = 15000;
    step();
    assert(left_display.lit && right_display.lit);
    idle = 15001;
    step();
    assert(!left_display.lit && right_display.lit);
    idle = 4000000000u;
    step();
    assert(!left_display.lit && right_display.lit);
    write_settings_asleep_after(false, SCREENS_ALWAYS, cells, 0xFFFF);
    idle = 300000;
    step();
    assert(left_display.lit);
    idle = 300001;
    step();
    assert(!left_display.lit);
    idle = 0;
    step();
    assert(left_display.lit);
}

static uint32_t stored_checksum(bool right) {
    uint32_t value;
    assert(send(SCREENS_ANIMATION, right, 0, NULL, 0) == SCREENS_DONE);
    memcpy(&value, reply + 13, 4);
    return value;
}

static void the_stored_animation_can_be_recognised(void) {
    upload(true, 4, 10, 21);
    assert(stored_checksum(true) == checksum(4, 21));
    assert(run(SCREENS_ERASE, true, 0, 0, 0) == SCREENS_DONE);
    assert(stored_checksum(true) == 0);
}

static void the_mac_can_choose_a_layer(void) {
    layer_state = 1u << 3;
    assert(send(SCREENS_FOLLOW, false, 5, NULL, 0) == SCREENS_DONE);
    assert(layer_state == (1u << 3 | 1u << 5));
    now += 9000;
    assert(send(SCREENS_FOLLOW, false, 5, NULL, 0) == SCREENS_DONE);
    now += 9000;
    left_screens_task();
    assert(layer_state == (1u << 3 | 1u << 5));
    layer_state &= ~(1u << 5);
    assert(send(SCREENS_FOLLOW, false, 5, NULL, 0) == SCREENS_DONE);
    assert(layer_state == 1u << 3);
    assert(send(SCREENS_FOLLOW, false, 6, NULL, 0) == SCREENS_DONE);
    assert(layer_state == (1u << 3 | 1u << 6));
    assert(send(SCREENS_FOLLOW, false, 16, NULL, 0) == SCREENS_REJECTED);
    now += 10001;
    left_screens_task();
    assert(layer_state == 1u << 3);
    layer_state = 0;
}

static void texts_follow_the_keyboard(void) {
    uint8_t cells[80] = {0};
    memset(cells, SCREENS_LAYER, 5);
    memset(cells + 5, SCREENS_WPM, 3);
    memset(cells + 10, SCREENS_CAPS, 5);
    memset(cells + 15, SCREENS_FIRST_VALUE, 5);
    memcpy(cells + 20, "ABCDENOPS0123456789-:% V", 24);
    write_settings(false, SCREENS_ALWAYS, cells);
    layer = 0;
    speed = 105;
    step();
    const uint8_t *shown = left_display.pixels;
    assert(memcmp(shown + 1 + 6, shown + 4 * 32 + 1, 6) == 0);
    assert(memcmp(shown + 1, shown + 4 * 32 + 1 + 6, 6) == 0);
    assert(memcmp(shown + 32 + 1, shown + 6 * 32 + 1, 6) == 0);
    assert(memcmp(shown + 32 + 1 + 6, shown + 5 * 32 + 1 + 24, 6) == 0);
    for (uint8_t index = 0; index < 32; index++) {
        assert(shown[2 * 32 + index] == 0);
    }
    assert(memcmp(shown + 3 * 32 + 1, shown + 7 * 32 + 1 + 24, 6) == 0);
    leds.caps_lock = true;
    layer          = 1;
    assert(send(SCREENS_VALUE, false, 0, "B 87%", 5) == SCREENS_DONE);
    assert(send(SCREENS_VALUE, false, 7, "22 C ", 5) == SCREENS_DONE);
    assert(send(SCREENS_VALUE, false, 8, "B 87%", 5) == SCREENS_REJECTED);
    step();
    assert(memcmp(shown + 1, shown + 4 * 32 + 1 + 12, 6) == 0);
    assert(memcmp(shown + 2 * 32 + 1, shown + 4 * 32 + 1 + 12, 6) == 0);
    assert(memcmp(shown + 3 * 32 + 1, shown + 4 * 32 + 1 + 6, 6) == 0);
    layer = 15;
    step();
    assert(memcmp(shown + 1, shown + 4 * 32 + 1 + 12, 6) == 0);
    now += 90001;
    step();
    assert(memcmp(shown + 3 * 32 + 1, shown + 7 * 32 + 1 + 24, 6) == 0);
    memset(cells, 0, sizeof(cells));
    write_settings(false, SCREENS_ALWAYS, cells);
    assert(left_oled_task_user());
}

static void animations_can_wait_for_typing(void) {
    uint8_t cells[80] = {0};
    upload(true, 20, 10, 7);
    now  = 200 * 1000 + 700;
    write_settings(true, SCREENS_TYPING, cells);
    idle = 1001;
    step();
    shows(&right_display, 0, 7);
    idle = 1000;
    step();
    shows(&right_display, 7, 7);
    cells[0] = 'A';
    write_settings(true, SCREENS_ALWAYS, cells);
    idle = 5000;
    step();
    for (uint32_t index = 7; index < SCREENS_FRAME_BYTES; index++) {
        assert(right_display.pixels[index] == pixel(7, index, 7));
    }
    assert(right_display.pixels[0] == pixel(7, 0, 7) && right_display.pixels[1] == 0x7C);
    idle = 0;
}

static void other_commands_stay_unhandled(void) {
    uint8_t data[32] = {0x41};
    left_raw_hid_receive_kb(data, sizeof(data));
    assert(data[0] == 0xFF);
}

static void display_options_and_reactive_modes_work(void) {
    uint8_t cells[80] = {0};
    memset(cells, SCREENS_MODS, 5);
    upload(false, 4, 10, 11);
    write_settings_full(false, SCREENS_REACTIVE, cells, 300, 128, SCREENS_FLAG_INVERT);
    mods = 0x88 | 0x22;
    idle = 200;
    step();
    assert(left_display.brightness == 128);
    assert(left_display.inverted);
    idle = 50;
    step();
    mods = 0;
    write_settings_full(false, SCREENS_ALWAYS, cells, 300, 255, 0);
    step();
    assert(left_display.brightness == 255);
    assert(!left_display.inverted);
}

int main(void) {
    left_screens_init();
    right_screens_init();
    starts_with_text();
    live_frames_reach_each_half_and_expire();
    stored_animations_play_in_step();
    idle_keyboards_turn_the_screens_off();
    damaged_or_incomplete_uploads_never_play();
    a_missing_half_is_reported();
    erasing_returns_to_text();
    texts_follow_the_keyboard();
    animations_can_wait_for_typing();
    each_half_sleeps_after_the_chosen_time();
    the_stored_animation_can_be_recognised();
    the_mac_can_choose_a_layer();
    display_options_and_reactive_modes_work();
    other_commands_stay_unhandled();
    puts("screens: all checks passed");
}
