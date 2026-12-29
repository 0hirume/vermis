local value = {}
value.field = value
value[1].field += 1
value = nil
value ..= ""
local copy: typeof(value) = nil
