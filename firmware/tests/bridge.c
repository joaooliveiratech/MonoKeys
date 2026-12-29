#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef void (*slave_callback_t)(uint8_t, const void *, uint8_t, void *);

typedef struct {
    uint8_t pixels[512];
    char    text[32];
    bool    lit;
    uint8_t brightness;
    bool    inverted;
} display_t;

bool             interrupts_enabled = true;
bool             cable_connected    = true;
slave_callback_t other_half;
static uint32_t  now = 0;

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
static uint8_t layer = 1;
static uint8_t speed = 72;
static led_t   leds  = {.caps_lock = true};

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
    return 0x88 | 0x11 | 0x22;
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
    return 0;
}

uint32_t save_and_disable_interrupts(void) {
    interrupts_enabled = false;
    return 1;
}

void restore_interrupts(uint32_t state) {
    interrupts_enabled = state;
}

static void show_displays(const uint8_t *packet) {
    memcpy(&now, packet + 1, sizeof(now));
    left_oled_task_user();
    right_oled_task_user();
    fwrite(left_display.pixels, 1, sizeof(left_display.pixels), stdout);
    fwrite(right_display.pixels, 1, sizeof(right_display.pixels), stdout);
}

int main(int count, char **arguments) {
    uint32_t lost_every = count > 1 ? strtoul(arguments[1], NULL, 10) : 0;
    uint32_t exchanges  = 0;
    uint32_t packets    = 0;
    uint8_t  packet[32];
    left_screens_init();
    right_screens_init();
    while (fread(packet, 1, sizeof(packet), stdin) == sizeof(packet)) {
        if (packet[0] == 0) {
            show_displays(packet);
        } else {
            bool to_right = packet[2] & 0x80;
            bool lost     = lost_every && to_right && ++exchanges % lost_every == 0;
            bool executed = exchanges / (lost_every ? lost_every : 1) % 2;
            cable_connected = !lost || executed;
            left_raw_hid_receive_kb(packet, sizeof(packet));
            cable_connected = true;
            if (lost) {
                memset(packet + 3, 0, sizeof(packet) - 3);
                packet[3] = 3;
            }
            if (++packets % 3 != 1) {
                left_screens_task();
                right_screens_task();
            }
            fwrite(packet, 1, sizeof(packet), stdout);
        }
        fflush(stdout);
    }
}
