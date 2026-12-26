#include "measure.h"

/* Rust 入口把字节借给本函数。先调用 Rust 的 UTF-8 计数器，再由 C 统计逻辑行。 */
int rbr_measure(const unsigned char *data, size_t len, RbrStats *out) {
    if (out == NULL || (data == NULL && len != 0)) {
        return 1;
    }
    size_t scalars;
    int status = rbr_count_utf8(data, len, &scalars);
    if (status != 0) {
        return status; /* 不读未初始化的 scalars，也不改调用方的输出。 */
    }

    size_t lines = 0;
    for (size_t i = 0; i < len; ++i) {
        if (data[i] == '\n') {
            ++lines;
        }
    }
    /* 短路求值让空输入不会访问 data[-1]。末行未换行时补计一次。 */
    if (len != 0 && data[len - 1] != '\n') {
        ++lines;
    }
    out->lines = lines;
    out->scalars = scalars;
    out->bytes = len;
    return 0;
}
