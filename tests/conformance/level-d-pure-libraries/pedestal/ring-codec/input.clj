(ns d.pedestal.ring-codec
  (:require [ring.util.codec :as codec]))

;; Differential run of the original, unmodified ring.util.codec 1.2.0 from the
;; pinned corpus (#452, #453, #465, #462).

(defn units [s] (mapv int s))

;; percent-encode / percent-decode with the default, a named and a Charset value.
(println (codec/percent-encode "a b/é😀") (codec/percent-encode "" "UTF-8"))
(println (codec/percent-decode "a%20b%2F%C3%A9%F0%9F%98%80") (codec/percent-decode "%c3%a9" "utf8")
         (codec/percent-decode "100%") (codec/percent-decode "%$%24"))
(println (units (codec/percent-decode "%C3x%FF")))

;; url-encode / url-decode.
(println (codec/url-encode "a b&c=d/é~_.-+") (codec/url-decode "a%20b%26c%3Dd%2F%C3%A9"))
(println (codec/url-encode "$1 \\0") (codec/url-decode "$1%20%5C0"))

;; base64-encode / base64-decode.
(println (codec/base64-encode (.getBytes "hello world" "UTF-8"))
         (String. (codec/base64-decode "aGVsbG8gd29ybGQ=") "UTF-8")
         (vec (codec/base64-decode "//79")))

;; form-encode over strings, maps, sequential and set values, other values and nil.
(println (codec/form-encode "a b&c") (codec/form-encode 42) (codec/form-encode nil))
(println (codec/form-encode {:a "1 2" "b" ["x" "y"] :c #{"q" "p"}}))
(println (codec/form-encode {:k :v :n 1.5} "UTF-8"))

;; form-decode-str / form-decode-map / form-decode.
(println (codec/form-decode-str "a+b%26c") (codec/form-decode-str "plain")
         (codec/form-decode-str "bad%zz"))
(println (codec/form-decode "a=1&b=2&a=3&a=4") (codec/form-decode "q=a+b%26c&empty=&=v&flag&&")
         (codec/form-decode "no-equals+sign"))
(println (codec/form-decode-map "x=%C3%A9&y=%zz&z=1") (codec/form-decode "" "UTF-8"))

;; assoc-conj.
(println (codec/assoc-conj {} :a 1) (codec/assoc-conj {:a 1} :a 2)
         (codec/assoc-conj {:a [1 2]} :a 3))
