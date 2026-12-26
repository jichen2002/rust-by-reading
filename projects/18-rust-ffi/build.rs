//! Cargo 在编译 Rust 包之前运行本脚本。cc 选择目标平台的编译器并通知 Cargo 链接。

fn main() {
    // 改动头文件也要重编译 C。如果只跟踪 .c，可能让新 Rust 布局遇到旧 C 代码。
    println!("cargo::rerun-if-changed=c/measure.h");
    println!("cargo::rerun-if-changed=c/measure.c");
    // file 把源文件加入构建配置，返回 &mut Build，因此能继续调用 compile。
    // rbr_measure 是生成的静态库名。库对外提供哪些函数由源文件中的定义决定。
    cc::Build::new().file("c/measure.c").compile("rbr_measure");
}
