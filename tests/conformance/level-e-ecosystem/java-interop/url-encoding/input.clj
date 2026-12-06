(ns e.java-interop.url-encoding
  (:import (java.net URLEncoder URLDecoder)))

;; Shapes of io.pedestal.http.route encode-query-part/decode-query-part.
(defn encode-query-part [^String string] (URLEncoder/encode string "UTF-8"))
(defn decode-query-part [^String string] (URLDecoder/decode string "UTF-8"))

(println (encode-query-part "abc XYZ 019 .-*_"))
(println (encode-query-part "a+b=c&d/e?f#g~h%i\"j'k"))
(println (encode-query-part "ção ✓ 😀"))
(println (encode-query-part ""))
(println (java.net.URLEncoder/encode "x y" "utf-8"))
(println (decode-query-part "a+b%20c%3D%26"))
(println (decode-query-part "%C3%A7%C3%A3o+%E2%9C%93+%F0%9F%98%80"))
(println (decode-query-part "%c3%a7") (decode-query-part "") (decode-query-part "no-escapes"))
(println (= "ção ✓ 😀 +%" (decode-query-part (encode-query-part "ção ✓ 😀 +%"))))
(defn units [s] (vec (map int (vec s))))
(println (units (decode-query-part "%FF")) (units (decode-query-part "%E2%9C"))
         (units (decode-query-part "%ED%A0%80x")) (units (decode-query-part "%F0%9F%98")))
(println (units (decode-query-part "%C3%C3%A7%80%C0%AF%F4%90%80%80"))
         (units (decode-query-part "%C3é")) (decode-query-part "%+1") (units (decode-query-part "%-0")))
(println (encode-query-part (str "a" (char 55357) "b" (char 56832)))
         (encode-query-part "%\u00ff"))
(doseq [bad ["%" "%4" "%zz" "a%2" "%4z" "%-1" "%+" "%+-" "%%41" "x%é"]]
  (println (try (decode-query-part bad)
                (catch IllegalArgumentException e (str "IAE: " (.getMessage e))))))
