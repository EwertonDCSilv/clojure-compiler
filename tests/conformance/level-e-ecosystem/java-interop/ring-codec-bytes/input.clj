(ns e.java-interop.ring-codec-bytes
  (:require [clojure.string :as str])
  (:import java.nio.charset.Charset
           (java.net URLEncoder URLDecoder)
           java.util.Base64))

;; Shapes of ring.util.codec 1.2.0 (pinned with Pedestal 0.8.2-beta-10): byte
;; arrays, Charset, String over bytes and Base64.

(def utf-8 (Charset/forName "UTF-8"))

(defn to-charset [s]
  (if (nil? s) utf-8 (if (string? s) (Charset/forName s) s)))

(defn percent-encode [unencoded encoding]
  (->> (.getBytes unencoded (to-charset encoding))
       (map (partial format "%%%02X"))
       (str/join)))

(defn parse-bytes [encoded-bytes]
  (let [encoded-len (count encoded-bytes)
        bs (byte-array (/ encoded-len 3))]
    (loop [encoded-index 1, byte-index 0]
      (if (< encoded-index encoded-len)
        (let [encoded-byte (subs encoded-bytes encoded-index (+ encoded-index 2))
              b (.byteValue (Integer/valueOf encoded-byte 16))]
          (aset bs byte-index b)
          (recur (+ encoded-index 3) (inc byte-index)))
        bs))))

(defn percent-decode [encoded encoding]
  (let [encoding (to-charset encoding)]
    (str/replace encoded #"(?:%[A-Fa-f0-9]{2})+"
                 (fn [chars] (String. (parse-bytes chars) encoding)))))

(defn base64-encode [unencoded] (String. (.encode (Base64/getEncoder) unencoded)))
(defn base64-decode [encoded] (.decode (Base64/getDecoder) encoded))

(defn items [bs] (mapv #(aget bs %) (range (alength bs))))

(defn attempt [f]
  (try (f)
       (catch ArrayIndexOutOfBoundsException e [:aioobe (.getMessage e)])
       (catch NumberFormatException e [:nfe (.getMessage e)])
       (catch IllegalArgumentException e [:iae (.getMessage e)])
       (catch java.io.IOException e [:io (.getMessage e)])))

;; Byte arrays: signed Byte items, zero-filled, mutable through aset.
(let [bs (byte-array 3)]
  (println (items bs) (alength bs) (count bs) (aset bs 1 (byte -5)) (items bs)))
(let [bs (byte-array [1 -1 127 128 -129 255])]
  (println (items bs) (vec bs) (seq bs) (class (aget bs 1)) (first bs) (seq (byte-array 0))))
(println (items (byte-array 0)) (alength (byte-array 0)) (vec (byte-array 2 (byte 7))))
(println (attempt #(aget (byte-array 2) 2)) (attempt #(aset (byte-array 2) -1 (byte 1))))
(println (map (partial format "%%%02X") (byte-array [0 15 -1 -128 127])))

;; Integer/valueOf with and without a radix, and .byteValue truncation.
(println (Integer/valueOf "12") (Integer/valueOf "c3" 16) (Integer/valueOf "-80" 16)
         (Integer/valueOf "7fffffff" 16) (Integer/valueOf "+zz" 36) (Integer/valueOf "-101" 2))
(println (.byteValue (Integer/valueOf "c3" 16)) (.byteValue 200) (.byteValue -129)
         (.byteValue (byte 9)) (class (.byteValue 1)))
(doseq [[s radix] [["zz" 16] ["80000000" 16] ["" 16] ["-" 10] ["12a" 10] ["9" 8]]]
  (println (attempt #(Integer/valueOf s radix))))
(println (attempt #(Integer/valueOf "zz")) (attempt #(Integer/valueOf "2147483648")))

;; Charset: UTF-8 under any case, and UTF8.
(println (str utf-8) (str (Charset/forName "utf8")) (= "UTF-8" (str (to-charset "Utf-8"))))

;; String over bytes, with a charset name or value; malformed UTF-8 replaced.
(println (String. (byte-array [104 105])) (String. (byte-array [-61 -87]) "UTF-8")
         (String. (byte-array [-61 -87]) utf-8) (String. (byte-array 0) utf-8))
(println (mapv int (String. (byte-array [-61 104 -1]) "utf-8")))
(println (vec (.getBytes "é✓" utf-8)) (vec (.getBytes "a" "UTF-8")))

;; ring.util.codec percent-encode / percent-decode.
(println (percent-encode "a b/é" nil) (percent-encode "" "UTF-8") (percent-encode "😀" utf-8))
(println (percent-decode "a%20b%2F%C3%A9" nil) (percent-decode "%F0%9F%98%80!" "UTF-8")
         (percent-decode "%c3%a9" utf-8) (percent-decode "plain" nil))
(println (mapv int (percent-decode "%C3x%FF" nil)))

;; URLEncoder / URLDecoder with a Charset value.
(println (URLEncoder/encode "a b&é" utf-8) (URLDecoder/decode "a+b%26%C3%A9" utf-8))

;; Base64: basic alphabet with padding.
(println (base64-encode (.getBytes "hello" utf-8)) (base64-encode (byte-array 0))
         (base64-encode (byte-array [-1 -2])) (base64-encode (byte-array [-5 -17 -66])))
(println (String. (base64-decode "aGVsbG8=") utf-8) (vec (base64-decode "//4="))
         (vec (base64-decode "//4")) (vec (base64-decode "")) (vec (base64-decode "++/v")))
(println (vec (.decode (Base64/getDecoder) (.getBytes "aGk=" utf-8))))
(doseq [bad ["a" "a$==" "aGk=x" "aG=k" "aGVsb" "aGk=="]]
  (println (attempt #(vec (base64-decode bad)))))
