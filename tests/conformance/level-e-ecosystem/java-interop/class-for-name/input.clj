(ns e.java-interop-class-for-name)

;; Class/forName with one and three arguments over the build's classes, and
;; clojure.lang.RT/baseLoader, as tools.reader's read-ctor uses them (#907).

(defrecord Point [x y])
(deftype Box [v])

(prn (= String (Class/forName "java.lang.String"))
     (= clojure.lang.IFn (Class/forName "clojure.lang.IFn"))
     (= java.util.Date (Class/forName "java.util.Date")))
(prn (= Point (Class/forName "e.java_interop_class_for_name.Point"))
     (= (class (->Point 1 2)) (Class/forName "e.java_interop_class_for_name.Point"))
     (= Box (Class/forName "e.java_interop_class_for_name.Box")))
(prn (= String (Class/forName "java.lang.String" false (clojure.lang.RT/baseLoader)))
     (= Point (Class/forName (name 'e.java_interop_class_for_name.Point) false
                             (clojure.lang.RT/baseLoader))))
(prn (some? (clojure.lang.RT/baseLoader)))
(doseq [n ["no.such.Klass" "e.java_interop_class_for_name.Missing" "String"]]
  (prn (try (Class/forName n)
            (catch ClassNotFoundException e [(class e) (.getMessage e)]))))
(prn (try (Class/forName "no.such.Klass" false (clojure.lang.RT/baseLoader))
          (catch Exception e (.getMessage e))))
