local outer = 1

type function reads()
    return outer
end

type function assigns()
    outer = 2
end

type function own(value)
    local inner = value
    inner = types.number
    return inner
end
