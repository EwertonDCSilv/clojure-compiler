(ns nsmap.fixture (:require [not.loaded.lib :as-alias lib]))
(println (= #::lib{:a 1} {:not.loaded.lib/a 1}) (keys #::lib{:a 1}))
(println (= #::{:b 2} {:nsmap.fixture/b 2}) (keys #::{:b 2}))
(println (:not.loaded.lib/a #::lib{:a 1}) (keys #:p{:x 1 :_/y 2}))
