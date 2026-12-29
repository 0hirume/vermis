local value = 1

local function outer()
    return value + call()
end

value = 2
