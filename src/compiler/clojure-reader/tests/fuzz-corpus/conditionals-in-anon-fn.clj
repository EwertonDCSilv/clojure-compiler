#(#?(:clj %1 :cljs %9) #_%3 `(~%2))
#?(:cljs #js {:a 1} :default #a.P{:x 1})
[#?@(:clj [1 #?@(:clj [2 3])])]
