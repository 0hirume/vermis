local value, fixed = 1, 2
local function change()
    value = fixed
    return fixed
end
change()
return value
