(ns host-string-trim-test (:require [clojure.string :as string]))
(let [unchanged "😀"
      controls (str (char 0) (char 8) " 😀 " (char 31))]
  (prn (identical? unchanged (.trim unchanged)))
  (prn (.trim controls) (mapv int (string/trim controls)))
  (prn (.trim " \t hello\r\n "))
  (prn (.trim (str (char 0) (char 31))))
  (prn (mapv int (.trim " \u00a0😀\u2003 ")))
  (prn (mapv int (.trim (str " " (char 0xd800) " "))))
  (prn (.trim "") (.trim (str "abc" (char 0) "def"))))
