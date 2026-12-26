#ifndef RBR_MEASURE_H
#define RBR_MEASURE_H
#include <stddef.h>

/* 与 Rust 的 #[repr(C)] Stats 逐字段对应。两个入口都不接管调用方的缓冲区。 */
typedef struct {
    size_t lines;
    size_t scalars;
    size_t bytes;
} RbrStats;

/* 0 成功，1 参数错误，2 非法 UTF-8。只有成功时写出结果。
 * 输入连续可读且调用期间不变，长度为零时允许 NULL。
 * 输出必须有效、对齐、可写，且与输入不重叠。 */
int rbr_count_utf8(const unsigned char *data, size_t len, size_t *out); /* Rust 提供 */
int rbr_measure(const unsigned char *data, size_t len, RbrStats *out); /* C 提供 */
#endif
