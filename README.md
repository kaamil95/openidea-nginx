# OpenIDEA Nginx Configuration

为 OpenIDEA 编辑 NGINX 配置提供指令、变量、字符串和注释高亮，在结构视图中按层级浏览 server、location 等配置块，并折叠多行块。编辑时可发现未闭合引号、括号不配对、块尾或文件尾缺少分号等结构问题。支持中文及多行参数。

## 安装

从 GitHub Releases 下载 .oiplugin，在 OpenIDEA 的「设置 → 插件」菜单中选择从包文件安装。打开 nginx.conf 或站点的 .conf 文件。插件会关联 .conf 扩展名，也可能匹配其他应用使用的同名扩展名。

检查仅覆盖 NGINX 配置结构，不读取 include 目标，不校验指令参数，不分析内嵌 Lua。两个连续指令间漏分号时可能被解释为多行参数。部署前仍需在实际 NGINX 环境运行 nginx -t。

## 构建

需要 Git、Rust、原生链接器和 PowerShell 7。先运行 rustup target add wasm32-wasip2，再运行 ./build.ps1。脚本拉取 OpenIDEA v0.1.57 SDK，执行测试并把可安装文件写入 release/。

## 来源与许可证

本项目按 MIT 许可发布。解析器参考 [meanmail.dev 的 2024.2 版本语法](https://github.com/meanmail-dev/nginx-intellij-plugin/blob/2024.2/src/main/kotlin/dev/meanmail/Nginx.bnf)，保留[原 MIT 许可](licenses/meanmail-MIT.txt)。编辑器集成使用 [OpenIDEA Rust SDK](https://github.com/l0ng-ai/openidea/tree/v0.1.57/sdk/rust/openidea-plugin)（Apache-2.0）。插件独立运行，无需 IntelliJ、JVM 或本机 nginx。
