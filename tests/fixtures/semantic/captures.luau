local used, changed, own = 1, 2, 3
local function outer()
    return function()
        changed += used
    end
end
own = 4
