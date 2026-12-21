.pragma library

function equalValue(left, right) {
    if (left === right) {
        return true
    }
    if (typeof left === "number" && typeof right === "number" && isNaN(left) && isNaN(right)) {
        return true
    }
    if (left === null || right === null || left === undefined || right === undefined) {
        return false
    }
    if (typeof left !== typeof right) {
        return false
    }
    if (Array.isArray(left) || Array.isArray(right)) {
        if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
            return false
        }
        for (let i = 0; i < left.length; i++) {
            if (!equalValue(left[i], right[i])) {
                return false
            }
        }
        return true
    }
    if (typeof left === "object") {
        const leftKeys = Object.keys(left)
        const rightKeys = Object.keys(right)
        if (leftKeys.length !== rightKeys.length) {
            return false
        }
        for (let k = 0; k < leftKeys.length; k++) {
            const key = leftKeys[k]
            if (!Object.prototype.hasOwnProperty.call(right, key)) {
                return false
            }
            if (!equalValue(left[key], right[key])) {
                return false
            }
        }
        return true
    }
    return false
}

function setScalar(target, prop, nextVal) {
    if (target[prop] === nextVal) {
        return 0
    }
    target[prop] = nextVal
    return 1
}

function setColor(target, prop, nextHex) {
    const nextStr = String(nextHex || "").trim()
    if (nextStr.length === 0) {
        return 0
    }
    if (String(target[prop]).toLowerCase() === nextStr.toLowerCase()) {
        return 0
    }
    target[prop] = nextStr
    return 1
}

function setDeep(target, prop, nextVal) {
    if (equalValue(target[prop], nextVal)) {
        return 0
    }
    target[prop] = nextVal
    return 1
}

function setBool(target, prop, rawVal) {
    return setScalar(target, prop, Boolean(rawVal))
}

function setString(target, prop, rawVal, fallback) {
    const nextStr = (rawVal !== undefined && rawVal !== null)
        ? String(rawVal)
        : String(fallback === undefined ? "" : fallback)
    return setScalar(target, prop, nextStr)
}

function setInt(target, prop, rawVal, fallback, minVal, maxVal) {
    let num = Number(rawVal !== undefined && rawVal !== null ? rawVal : fallback)
    if (isNaN(num)) {
        num = Number(fallback || 0)
    }
    num = Math.round(num)
    if (minVal !== undefined && num < minVal) {
        num = minVal
    }
    if (maxVal !== undefined && num > maxVal) {
        num = maxVal
    }
    return setScalar(target, prop, num)
}
