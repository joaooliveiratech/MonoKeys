#include <assert.h>
#include <string.h>

#include "quantum.h"

uint8_t   flash_memory[FLASH_BYTES];
display_t display;

extern bool             interrupts_enabled;
extern bool             cable_connected;
extern slave_callback_t other_half;

bool is_keyboard_left(void) {
    return IS_LEFT;
}

bool is_keyboard_master(void) {
    return IS_LEFT;
}

void flash_range_erase(uint32_t offset, size_t length) {
    assert(!interrupts_enabled && offset % FLASH_SECTOR_SIZE == 0 && length % FLASH_SECTOR_SIZE == 0);
    assert(offset >= 0x80000 && offset + length <= 0xFE000);
    memset(flash_memory + offset, 0xFF, length);
}

void flash_range_program(uint32_t offset, const uint8_t *data, size_t length) {
    assert(!interrupts_enabled && offset % FLASH_PAGE_SIZE == 0 && length % FLASH_PAGE_SIZE == 0);
    assert(offset >= 0x80000 && offset + length <= 0xFE000);
    for (size_t index = 0; index < length; index++) {
        flash_memory[offset + index] &= data[index];
    }
}

void oled_write_raw(const char *data, uint16_t size) {
    memcpy(display.pixels, data, size);
}

void oled_write_ln_P(const char *data, bool invert) {
    strcat(display.text, data);
}

bool oled_on(void) {
    return display.lit = true;
}

bool oled_off(void) {
    return display.lit = false;
}

void oled_clear(void) {
    memset(&display, 0, sizeof(display));
}

void oled_set_brightness(uint8_t level) {
    display.brightness = level;
}

void oled_invert(bool invert) {
    display.inverted = invert;
}

void transaction_register_rpc(int8_t id, slave_callback_t callback) {
    if (!is_keyboard_master()) {
        other_half = callback;
    }
}

bool transaction_rpc_exec(int8_t id, uint8_t request_size, const void *request, uint8_t reply_size, void *reply) {
    if (!cable_connected) {
        return false;
    }
    other_half(request_size, request, reply_size, reply);
    return true;
}
