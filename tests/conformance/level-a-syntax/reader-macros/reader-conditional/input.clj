#?(:cljn 1 :clj 2)
#?(:clj :jvm-dialect :cljs :js)
#?(:cljs 1 :default :fallback)
[1 #?(:cljs 2) 3]
#?(:cljs #js {:a 1} :clj [:tag-in-unselected-branch])
#?,
(:a/clj 1 :clj 2)
