(let [{:strs [x] :syms [y]} {"x" 1 (quote y) 2}]
  (prn x y))
