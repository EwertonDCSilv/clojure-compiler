;; clojure.java.browse: the lazily resolved opener script and browse-url, and
;; the clojure.string/trim-newline it uses (#1229).
(ns user
  (:require [clojure.java.browse :as browse]
            [clojure.string :as str]))

(prn @browse/*open-url-script*)
(reset! browse/*open-url-script* "true")
(prn (browse/browse-url "http://localhost/") (browse/browse-url 42))
(prn @browse/*open-url-script*)
(prn (str/trim-newline "path\r\n\n") (str/trim-newline "b \n") (str/trim-newline "") (str/trim-newline "\n"))
