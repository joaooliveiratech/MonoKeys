#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define JOIN(prefix, name) prefix##_##name
#define NAMED(prefix, name) JOIN(prefix, name)
#define HALF_NAME(name) NAMED(HALF, name)

#define screens_init HALF_NAME(screens_init)
#define screens_task HALF_NAME(screens_task)
#define raw_hid_receive_kb HALF_NAME(raw_hid_receive_kb)
#define oled_init_user HALF_NAME(oled_init_user)
#define oled_task_user HALF_NAME(oled_task_user)
#define flash_memory HALF_NAME(flash_memory)
#define display HALF_NAME(display)
#define is_keyboard_left HALF_NAME(is_keyboard_left)
#define is_keyboard_master HALF_NAME(is_keyboard_master)
#define flash_range_erase HALF_NAME(flash_range_erase)
#define flash_range_program HALF_NAME(flash_range_program)
#define oled_write_raw HALF_NAME(oled_write_raw)
#define oled_write_ln_P HALF_NAME(oled_write_ln_P)
#define oled_on HALF_NAME(oled_on)
#define oled_off HALF_NAME(oled_off)
#define oled_clear HALF_NAME(oled_clear)
#define oled_set_brightness HALF_NAME(oled_set_brightness)
#define oled_invert HALF_NAME(oled_invert)
#define transaction_register_rpc HALF_NAME(transaction_register_rpc)
#define transaction_rpc_exec HALF_NAME(transaction_rpc_exec)

#define FLASH_SECTOR_SIZE 4096
#define FLASH_PAGE_SIZE 256
#define RPC_M2S_BUFFER_SIZE 32
#define RPC_S2M_BUFFER_SIZE 32
#define FLASH_BYTES 0x100000
#define XIP_BASE ((uintptr_t)flash_memory)
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define PSTR(text) text
#define PROGMEM
#define memcpy_P memcpy
#define SCREENS_RELAY 1
#define MOD_MASK_CTRL 0x11
#define MOD_MASK_SHIFT 0x22
#define MOD_MASK_ALT 0x44
#define MOD_MASK_GUI 0x88

typedef enum { OLED_ROTATION_0, OLED_ROTATION_270 = 3 } oled_rotation_t;
typedef void (*slave_callback_t)(uint8_t, const void *, uint8_t, void *);

typedef struct {
    uint8_t pixels[512];
    char    text[32];
    bool    lit;
    uint8_t brightness;
    bool    inverted;
} display_t;

extern uint8_t   flash_memory[FLASH_BYTES];
extern display_t display;

typedef uint32_t layer_state_t;
typedef struct {
    bool caps_lock;
} led_t;

extern layer_state_t layer_state;

void     layer_on(uint8_t layer);
void     layer_off(uint8_t layer);
uint8_t  get_highest_layer(layer_state_t state);
led_t    host_keyboard_led_state(void);
uint8_t  get_current_wpm(void);
uint8_t  get_mods(void);
uint32_t timer_read32(void);
uint32_t timer_elapsed32(uint32_t since);
uint32_t sync_timer_read32(void);
uint32_t last_input_activity_elapsed(void);
uint32_t save_and_disable_interrupts(void);
void     restore_interrupts(uint32_t state);
bool     is_keyboard_left(void);
bool     is_keyboard_master(void);
void     flash_range_erase(uint32_t offset, size_t length);
void     flash_range_program(uint32_t offset, const uint8_t *data, size_t length);
void     oled_write_raw(const char *data, uint16_t size);
void     oled_write_ln_P(const char *data, bool invert);
bool     oled_on(void);
bool     oled_off(void);
void     oled_clear(void);
void     oled_set_brightness(uint8_t level);
void     oled_invert(bool invert);
void     transaction_register_rpc(int8_t id, slave_callback_t callback);
bool     transaction_rpc_exec(int8_t id, uint8_t request_size, const void *request, uint8_t reply_size, void *reply);
void     raw_hid_receive_kb(uint8_t *data, uint8_t length);
bool     oled_task_user(void);
