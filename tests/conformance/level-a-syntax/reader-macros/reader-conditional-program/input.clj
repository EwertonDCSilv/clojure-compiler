(ns conditional.fixture)

(defn platform [] #?(:cljn "native" :clj "jvm" :cljs "js"))

(defn total [] (+ #?@(:cljs [js/x] :clj [1 2 3])))

(println (platform) (total) #?(:cljs (js/alert "no") :default :ok))
