(ns c.io-representation (:require [clojure.java.io :as io]))
(println (string? (io/as-file "path.txt")))
