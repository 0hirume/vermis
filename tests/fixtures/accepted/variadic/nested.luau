local function f(value, ...)
    local function g() end
    return function(...: number) return ... end, ...
end
