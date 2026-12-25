(ns conformance.char-and-short-arrays
  (:import (java.io PushbackReader StringReader)))

;; char[] and short[] arrays, `short`, String.getChars, (String. chars off n)
;; and the char[] read/unread of PushbackReader, as clojure.data.json uses them.
(let [a (char-array 3)
      b (char-array "json")
      c (char-array 4 \z)
      d (char-array 5 "ab")]
  (println (alength a) (map int a) (apply str b) (apply str c) (map int d))
  (aset b 0 \J)
  (println (aget b 0) (String. b) (String. b 1 2) (count b) (seq b) (vec b) (nth b 3))
  (println (try (aset b 0 65) (catch IllegalArgumentException _ :iae))
           (try (aget b 4) (catch ArrayIndexOutOfBoundsException e (ex-message e)))
           (try (String. b 2 3) (catch StringIndexOutOfBoundsException e (ex-message e)))))

(let [s (short-array 4)
      t (short-array [1 -2 300])]
  (aset s 1 (short 7))
  (println (vec s) (aget s 1) (vec t) (alength t) (short -32768) (short 32767))
  (println (try (short 40000) (catch IllegalArgumentException e (ex-message e)))
           (try (aset s 9 (short 1)) (catch ArrayIndexOutOfBoundsException e (ex-message e)))))

(let [buf (char-array 6)]
  (.getChars "hello world" 6 11 buf 1)
  (println (map int buf) (apply str (rest buf)))
  (println (try (.getChars "abc" 2 1 buf 0) (catch StringIndexOutOfBoundsException e (ex-message e)))
           (try (.getChars "abc" 0 3 buf 4) (catch IndexOutOfBoundsException e (ex-message e)))))

(let [r (PushbackReader. (StringReader. "abcdef") 4)
      buf (char-array 4)]
  (println (.read r buf 0 4) (apply str buf))
  (.unread r buf 1 2)
  (println (char (.read r)) (char (.read r)) (char (.read r)) (.read r buf 1 3) (aget buf 1))
  (println (.read r buf 0 4) (.read r buf 0 0))
  (println (try (.unread r (char-array 5) 0 5) (catch java.io.IOException e (ex-message e)))))
