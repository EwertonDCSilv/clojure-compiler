;; #917: the emulated BigInteger, BigInt, Numbers and BigDecimal members that
;; tools.reader's number reader and rewrite-clj's int->str use (ADR-0027 §8).
(ns bigint-interop
  (:import (clojure.lang BigInt Numbers)))
(defn format-error [f] (try (f) (catch NumberFormatException e (ex-message e))))
;; Constructors in any radix, with the JVM's NumberFormatException messages.
(prn (map #(format-error (fn [] (BigInteger. (first %) (int (second %)))))
          [["ff" 16] ["-101" 2] ["zz" 36] ["+0017" 8] ["12z" 10] ["" 16] ["+-1" 10] ["1" 40]
           ["7" 8] ["8" 8] ["-" 10] ["0000" 3] ["123456789abcdefg" 16] ["1012" 2]]))
(prn (BigInteger. "123456789012345678901234567890") (class (BigInteger. "5"))
     (format-error #(BigInteger. "12a")) (format-error #(BigInteger. "")))
;; Members.
(let [b (BigInteger. "123456789012345678901234567890")]
  (prn (.negate b) (class (.negate b)) (.bitLength b) (.bitLength (BigInteger. "-1"))
       (.bitLength (BigInteger. "0")) (.bitLength (BigInteger. "255")) (.bitLength (BigInteger. "-256"))
       (.bitLength (BigInteger. "-257")) (.longValue b) (.longValue (BigInteger. "-5"))
       (.longValue (BigInteger. "18446744073709551615")) (.longValue (BigInteger. "9223372036854775808"))
       (class (.longValue (BigInteger. "7"))) (.longValue (bigint 5)) (.longValue 6)))
(prn (.toString (BigInteger. "123456789012345678901234567890") 16) (.toString (BigInteger. "-255") 16)
     (.toString (BigInteger. "255") 99) (.toString (BigInteger. "35") 36) (.toString (biginteger 10) 2))
;; Statics.
(prn (BigInt/fromBigInteger (BigInteger. "5")) (class (BigInt/fromBigInteger (BigInteger. "5")))
     (Numbers/reduceBigInt (bigint 5)) (class (Numbers/reduceBigInt (bigint 5)))
     (Numbers/reduceBigInt (bigint "123456789012345678901234567890"))
     (class (Numbers/reduceBigInt (bigint "123456789012345678901234567890"))))
(prn (BigDecimal. "1.50") (class (BigDecimal. "1.50")) (BigDecimal. "-1E+3") (BigDecimal. 7)
     (format-error #(BigDecimal. "x")))
;; tools.reader's match-int and match-ratio, and rewrite-clj's int->str.
(defn match-int [sign digits radix big?]
  (let [bn (BigInteger. digits (int radix))
        bn (if (= "-" sign) (.negate bn) bn)]
    (if big?
      (BigInt/fromBigInteger bn)
      (if (< (.bitLength bn) 64) (.longValue bn) (BigInt/fromBigInteger bn)))))
(prn (match-int "-" "ff" 16 false) (match-int "" "777" 8 true) (match-int "" "99999999999999999999" 10 false)
     (map class [(match-int "" "1" 10 false) (match-int "" "1" 10 true) (match-int "-" "9223372036854775808" 10 false)]))
(prn (/ (-> "6" BigInteger. BigInt/fromBigInteger Numbers/reduceBigInt)
        (-> "4" BigInteger. BigInt/fromBigInteger Numbers/reduceBigInt))
     (map (fn [[n base]] (.toString (biginteger n) base)) [[255 16] [-8 2] [123456789 36]]))
;; Double/parseDouble, which tools.reader's match-float calls.
(prn (map #(format-error (fn [] (Double/parseDouble %)))
          ["1.5" " 2.5e3 " "1." ".5" "1e-400" "2.5d" "3F" "abc" "" "  " "1e" "NaNd" "1_0" "-7" "-0.0"])
     (= Double/POSITIVE_INFINITY (Double/parseDouble "1e400"))
     (let [n (Double/parseDouble "+NaN")] (not (== n n)))
     (= Double/NEGATIVE_INFINITY (Double/parseDouble " -Infinity"))
     (= 1.2345678901234568E29 (Double/parseDouble "123456789012345678901234567890")))
