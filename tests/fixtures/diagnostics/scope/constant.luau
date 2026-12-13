const limit = 1
limit = 2

do
    local limit = 3
    limit = 4
end

local function bump()
    limit += 1
end

repeat
    local limit = 5
until (function()
    limit = 6
end)()
