local same, other, truthy = 1, 1, 1
if condition then
    same = 1
    other = nil
    truthy = "text"
end
return same, other, truthy
