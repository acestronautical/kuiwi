// The one function FBInk takes from libi2c, which is not at hand when building for another device.
#pragma once

#include <linux/i2c-dev.h>
#include <linux/i2c.h>
#include <stdint.h>
#include <sys/ioctl.h>

static inline int32_t i2c_smbus_read_byte_data(int file, uint8_t command) {
    union i2c_smbus_data data;
    struct i2c_smbus_ioctl_data ask = { .read_write = I2C_SMBUS_READ, .command = command, .size = I2C_SMBUS_BYTE_DATA, .data = &data };
    return ioctl(file, I2C_SMBUS, &ask) < 0 ? -1 : data.byte;
}
