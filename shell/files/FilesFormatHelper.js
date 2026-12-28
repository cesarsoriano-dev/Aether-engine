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

function hexByteUpper(value) {
    const digits = "0123456789ABCDEF"
    const v = value & 0xff
    return "%" + digits.charAt((v >> 4) & 0x0f) + digits.charAt(v & 0x0f)
}

function isUriSafeByte(byte) {
    return (byte >= 0x41 && byte <= 0x5a)
        || (byte >= 0x61 && byte <= 0x7a)
        || (byte >= 0x30 && byte <= 0x39)
        || byte === 0x2f
        || byte === 0x2d
        || byte === 0x5f
        || byte === 0x2e
        || byte === 0x7e
}

function utf8BytesOf(text) {
    const str = String(text || "")
    const bytes = []
    for (let i = 0; i < str.length; i++) {
        let code = str.charCodeAt(i)
        if (code >= 0xd800 && code <= 0xdbff && (i + 1) < str.length) {
            const low = str.charCodeAt(i + 1)
            if (low >= 0xdc00 && low <= 0xdfff) {
                code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00)
                i += 1
            }
        }
        if (code <= 0x7f) {
            bytes.push(code)
        } else if (code <= 0x7ff) {
            bytes.push(0xc0 | (code >> 6))
            bytes.push(0x80 | (code & 0x3f))
        } else if (code <= 0xffff) {
            bytes.push(0xe0 | (code >> 12))
            bytes.push(0x80 | ((code >> 6) & 0x3f))
            bytes.push(0x80 | (code & 0x3f))
        } else {
            bytes.push(0xf0 | (code >> 18))
            bytes.push(0x80 | ((code >> 12) & 0x3f))
            bytes.push(0x80 | ((code >> 6) & 0x3f))
            bytes.push(0x80 | (code & 0x3f))
        }
    }
    return bytes
}

function encodeFileUri(rawPath) {
    const p = String(rawPath || "")
    if (p.length === 0 || p.charAt(0) !== "/") {
        return ""
    }
    const bytes = utf8BytesOf(p)
    let out = "file://"
    for (let i = 0; i < bytes.length; i++) {
        const b = bytes[i]
        if (isUriSafeByte(b)) {
            out += String.fromCharCode(b)
        } else {
            out += hexByteUpper(b)
        }
    }
    return out
}

function formatTextUriList(paths) {
    if (!Array.isArray(paths) || paths.length === 0) {
        return ""
    }
    let out = ""
    for (let i = 0; i < paths.length; i++) {
        const uri = encodeFileUri(paths[i])
        if (uri.length > 0) {
            out += uri + "\r\n"
        }
    }
    return out
}

function decodePercentUtf8(encoded) {
    const s = String(encoded || "")
    const bytes = []
    for (let i = 0; i < s.length; i++) {
        const ch = s.charCodeAt(i)
        if (ch === 0x25 && (i + 2) < s.length) {
            const hex = s.slice(i + 1, i + 3)
            const val = parseInt(hex, 16)
            if (Number.isFinite(val) && /^[0-9a-fA-F]{2}$/.test(hex)) {
                bytes.push(val)
                i += 2
                continue
            }
        }
        if (ch <= 0x7f) {
            bytes.push(ch)
        } else {
            const extra = utf8BytesOf(s.charAt(i))
            for (let j = 0; j < extra.length; j++) {
                bytes.push(extra[j])
            }
        }
    }
    let out = ""
    for (let i = 0; i < bytes.length; i++) {
        const b0 = bytes[i]
        if ((b0 & 0x80) === 0) {
            out += String.fromCharCode(b0)
        } else if ((b0 & 0xe0) === 0xc0 && (i + 1) < bytes.length) {
            out += String.fromCharCode(((b0 & 0x1f) << 6) | (bytes[i + 1] & 0x3f))
            i += 1
        } else if ((b0 & 0xf0) === 0xe0 && (i + 2) < bytes.length) {
            out += String.fromCharCode(
                ((b0 & 0x0f) << 12) | ((bytes[i + 1] & 0x3f) << 6) | (bytes[i + 2] & 0x3f)
            )
            i += 2
        } else if ((b0 & 0xf8) === 0xf0 && (i + 3) < bytes.length) {
            const cp = ((b0 & 0x07) << 18)
                | ((bytes[i + 1] & 0x3f) << 12)
                | ((bytes[i + 2] & 0x3f) << 6)
                | (bytes[i + 3] & 0x3f)
            const adj = cp - 0x10000
            out += String.fromCharCode(0xd800 + (adj >> 10), 0xdc00 + (adj & 0x3ff))
            i += 3
        } else {
            return ""
        }
    }
    return out
}

function urlToLocalPath(rawUrl) {
    const text = String(rawUrl || "").trim()
    if (text.indexOf("file://") !== 0) {
        return ""
    }
    let rest = text.slice(7)
    if (rest.indexOf("localhost/") === 0) {
        rest = rest.slice(9)
    }
    const decoded = decodePercentUtf8(rest)
    if (decoded.length === 0 || decoded.charAt(0) !== "/") {
        return ""
    }
    return decoded
}

function urlsToLocalPaths(urls) {
    if (!urls) {
        return []
    }
    const out = []
    for (let i = 0; i < urls.length; i++) {
        const p = urlToLocalPath(urls[i])
        if (p.length > 0 && out.indexOf(p) === -1) {
            out.push(p)
        }
    }
    return out
}

function isValidDropDirectory(dirPath, currentPath, draggedPaths) {
    const clean = String(dirPath || "").trim()
    if (clean.length === 0 || clean === String(currentPath || "")) {
        return false
    }
    if (!Array.isArray(draggedPaths) || draggedPaths.length === 0) {
        return false
    }
    for (let i = 0; i < draggedPaths.length; i++) {
        const src = String(draggedPaths[i] || "")
        if (src.length === 0 || src === clean || clean.indexOf(src + "/") === 0) {
            return false
        }
    }
    return true
}

function internalDragMode(dragEvent) {
    if (!dragEvent || !dragEvent.getDataAsString) {
        return ""
    }
    const marker = String(dragEvent.getDataAsString("application/x-aether-files-drag") || "").trim()
    if (marker === "copy" || marker === "move") {
        return marker
    }
    return ""
}
