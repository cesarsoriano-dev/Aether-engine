.pragma library

function detectFormatInfo(rawName, isDir, isSymlink) {
    if (isDir) {
        return { badge: "DIR", icon: "\uf07b" }
    }
    if (isSymlink) {
        return { badge: "LINK", icon: "\uf0c1" }
    }
    const name = String(rawName || "").trim().toLowerCase()
    if (name.length === 0) {
        return { badge: "FILE", icon: "\uf15b" }
    }
    if (name === "makefile" || name === "gnumakefile") {
        return { badge: "Make", icon: "\uf121" }
    }
    if (name === "dockerfile") {
        return { badge: "Docker", icon: "\uf121" }
    }
    if (name === "cmakelists.txt") {
        return { badge: "CMake", icon: "\uf121" }
    }
    if (name === "justfile") {
        return { badge: "Just", icon: "\uf121" }
    }
    if (name === ".env" || name.indexOf(".env.") === 0) {
        return { badge: "ENV", icon: "\uf013" }
    }
    const dot = name.lastIndexOf(".")
    if (dot <= 0 || dot === name.length - 1) {
        return { badge: "FILE", icon: "\uf15b" }
    }
    const ext = name.slice(dot + 1)
    if (ext === "txt" || ext === "log" || ext === "csv" || ext === "tsv") {
        return { badge: "TXT", icon: "\uf15c" }
    }
    if (ext === "md" || ext === "markdown" || ext === "mdx") {
        return { badge: "MD", icon: "\uf15c" }
    }
    if (ext === "cpp" || ext === "cc" || ext === "cxx" || ext === "hpp" || ext === "hh" || ext === "hxx") {
        return { badge: "C++", icon: "\uf121" }
    }
    if (ext === "c" || ext === "h") {
        return { badge: "C", icon: "\uf121" }
    }
    if (ext === "tex" || ext === "sty" || ext === "cls" || ext === "bib") {
        return { badge: "LaTeX", icon: "\uf15c" }
    }
    if (ext === "typ") {
        return { badge: "Typst", icon: "\uf15c" }
    }
    if (ext === "rs") {
        return { badge: "Rust", icon: "\uf121" }
    }
    if (ext === "py") {
        return { badge: "Python", icon: "\uf121" }
    }
    if (ext === "js" || ext === "mjs" || ext === "cjs") {
        return { badge: "JS", icon: "\uf121" }
    }
    if (ext === "ts" || ext === "tsx") {
        return { badge: "TS", icon: "\uf121" }
    }
    if (ext === "qml") {
        return { badge: "QML", icon: "\uf121" }
    }
    if (ext === "json") {
        return { badge: "JSON", icon: "\uf121" }
    }
    if (ext === "toml") {
        return { badge: "TOML", icon: "\uf013" }
    }
    if (ext === "yaml" || ext === "yml") {
        return { badge: "YAML", icon: "\uf013" }
    }
    if (ext === "ini" || ext === "cfg" || ext === "conf" || ext === "env") {
        return { badge: "CONF", icon: "\uf013" }
    }
    if (ext === "sh" || ext === "bash" || ext === "zsh" || ext === "fish") {
        return { badge: "Shell", icon: "\uf120" }
    }
    if (ext === "css" || ext === "scss" || ext === "sass" || ext === "less") {
        return { badge: "CSS", icon: "\uf121" }
    }
    if (ext === "html" || ext === "htm") {
        return { badge: "HTML", icon: "\uf121" }
    }
    if (ext === "xml") {
        return { badge: "XML", icon: "\uf121" }
    }
    if (ext === "sql") {
        return { badge: "SQL", icon: "\uf1c0" }
    }
    if (ext === "lua") {
        return { badge: "Lua", icon: "\uf121" }
    }
    if (ext === "zig") {
        return { badge: "Zig", icon: "\uf121" }
    }
    if (ext === "java") {
        return { badge: "Java", icon: "\uf121" }
    }
    if (ext === "kt" || ext === "kts") {
        return { badge: "Kotlin", icon: "\uf121" }
    }
    if (ext === "go") {
        return { badge: "Go", icon: "\uf121" }
    }
    if (ext === "rb") {
        return { badge: "Ruby", icon: "\uf121" }
    }
    if (ext === "php") {
        return { badge: "PHP", icon: "\uf121" }
    }
    if (ext === "nix") {
        return { badge: "Nix", icon: "\uf121" }
    }
    if (ext === "png" || ext === "jpg" || ext === "jpeg" || ext === "webp" || ext === "gif" || ext === "bmp" || ext === "svg" || ext === "ico" || ext === "avif") {
        return { badge: "IMG", icon: "\uf03e" }
    }
    if (ext === "mp4" || ext === "webm" || ext === "mkv" || ext === "mov" || ext === "avi") {
        return { badge: "VID", icon: "\uf03d" }
    }
    if (ext === "mp3" || ext === "flac" || ext === "ogg" || ext === "wav" || ext === "opus" || ext === "m4a") {
        return { badge: "AUD", icon: "\uf001" }
    }
    if (ext === "zip" || ext === "tar" || ext === "gz" || ext === "tgz" || ext === "xz" || ext === "txz" || ext === "zst" || ext === "tzst" || ext === "7z" || ext === "rar") {
        return { badge: "ARC", icon: "\uf1c6" }
    }
    if (ext === "pdf") {
        return { badge: "PDF", icon: "\uf1c1" }
    }
    return { badge: ext.slice(0, 6).toUpperCase(), icon: "\uf15b" }
}

function defaultNewFileName(entriesList) {
    const existing = ({})
    if (Array.isArray(entriesList)) {
        for (let i = 0; i < entriesList.length; i++) {
            const it = entriesList[i]
            if (it && it.name) {
                existing[String(it.name).toLowerCase()] = true
            }
        }
    }
    const base = "new file.txt"
    if (!existing[base]) {
        return base
    }
    for (let n = 2; n <= 9999; n++) {
        const candidate = "new file (" + String(n) + ").txt"
        if (!existing[candidate.toLowerCase()]) {
            return candidate
        }
    }
    return "new file.txt"
}

function stemEndIndex(rawName) {
    const text = String(rawName || "")
    const dot = text.lastIndexOf(".")
    return dot > 0 ? dot : text.length
}
