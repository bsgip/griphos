// Generated from schema/e-json-schema.json by `cargo run -p update-e-json`. Do not edit by hand.

#[doc = "An array of complex numbers"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ComplexArray(pub ::std::vec::Vec<ComplexNumber>);
impl ::std::ops::Deref for ComplexArray {
    type Target = ::std::vec::Vec<ComplexNumber>;
    fn deref(&self) -> &::std::vec::Vec<ComplexNumber> {
        &self.0
    }
}
impl ::std::convert::From<ComplexArray> for ::std::vec::Vec<ComplexNumber> {
    fn from(value: ComplexArray) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::vec::Vec<ComplexNumber>> for ComplexArray {
    fn from(value: ::std::vec::Vec<ComplexNumber>) -> Self {
        Self(value)
    }
}
#[doc = "A matrix of complex numbers"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ComplexMatrix(pub ::std::vec::Vec<ComplexArray>);
impl ::std::ops::Deref for ComplexMatrix {
    type Target = ::std::vec::Vec<ComplexArray>;
    fn deref(&self) -> &::std::vec::Vec<ComplexArray> {
        &self.0
    }
}
impl ::std::convert::From<ComplexMatrix> for ::std::vec::Vec<ComplexArray> {
    fn from(value: ComplexMatrix) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::vec::Vec<ComplexArray>> for ComplexMatrix {
    fn from(value: ::std::vec::Vec<ComplexArray>) -> Self {
        Self(value)
    }
}
#[doc = "Complex number, stored as [<real>, <imag>]"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ComplexNumber(pub TwoNumberArray);
impl ::std::ops::Deref for ComplexNumber {
    type Target = TwoNumberArray;
    fn deref(&self) -> &TwoNumberArray {
        &self.0
    }
}
impl ::std::convert::From<ComplexNumber> for TwoNumberArray {
    fn from(value: ComplexNumber) -> Self {
        value.0
    }
}
impl ::std::convert::From<TwoNumberArray> for ComplexNumber {
    fn from(value: TwoNumberArray) -> Self {
        Self(value)
    }
}
#[doc = "The component's unique ID"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct ComponentId(pub ::std::string::String);
impl ::std::ops::Deref for ComponentId {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<ComponentId> for ::std::string::String {
    fn from(value: ComponentId) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for ComponentId {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
impl ::std::fmt::Display for ComponentId {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        self.0.fmt(f)
    }
}
impl ::std::str::FromStr for ComponentId {
    type Err = ::std::convert::Infallible;
    fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
        Ok(Self(value.to_string()))
    }
}
#[doc = "A connection from an element's terminals to a node: the node ID, and the node phase to which each terminal is connected, in order. Only phases listed in the node's phs can be used."]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct Connection {
    pub node: ::std::string::String,
    #[doc = "A list of phases for an element terminal. Each phase must match one of the phases in the connected node. The same phase can be used for several terminals (e.g. for parallel conductors)."]
    pub phs: Phs,
}
#[doc = "An optionally switchable zero impedance connection between its connections, which have the same number of phases: the k-th phase of each connection is joined to the k-th phase of each of the others (not phases with the same name). E.g. [{node: b1, phs: [N]}, {node: b1, phs: [G]}] grounds b1's neutral"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct Connector {
    pub cons: TwoOrMoreConnections,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub i_max: ::std::option::Option<IMax>,
    pub id: ComponentId,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub in_service: ::std::option::Option<InService>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub switch_state: ::std::option::Option<ConnectorSwitchState>,
    #[serde(rename = "type")]
    pub type_: ConnectorType,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub user_data: ::std::option::Option<UserData>,
}
#[doc = "`ConnectorSwitchState`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ConnectorSwitchState {
    #[serde(rename = "closed")]
    Closed,
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "no_switch")]
    NoSwitch,
}
impl ::std::fmt::Display for ConnectorSwitchState {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Closed => f.write_str("closed"),
            Self::Open => f.write_str("open"),
            Self::NoSwitch => f.write_str("no_switch"),
        }
    }
}
impl ::std::str::FromStr for ConnectorSwitchState {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "closed" => Ok(Self::Closed),
            "open" => Ok(Self::Open),
            "no_switch" => Ok(Self::NoSwitch),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for ConnectorSwitchState {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for ConnectorSwitchState {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "`ConnectorType`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ConnectorType {
    Connector,
}
impl ::std::fmt::Display for ConnectorType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Connector => f.write_str("Connector"),
        }
    }
}
impl ::std::str::FromStr for ConnectorType {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Connector" => Ok(Self::Connector),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for ConnectorType {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for ConnectorType {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "Element Type"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ElementType(pub ::serde_json::Value);
impl ::std::ops::Deref for ElementType {
    type Target = ::serde_json::Value;
    fn deref(&self) -> &::serde_json::Value {
        &self.0
    }
}
impl ::std::convert::From<ElementType> for ::serde_json::Value {
    fn from(value: ElementType) -> Self {
        value.0
    }
}
impl ::std::convert::From<::serde_json::Value> for ElementType {
    fn from(value: ::serde_json::Value) -> Self {
        Self(value)
    }
}
#[doc = "A generator, with optional voltage control"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct Generator {
    pub cons: OneConnection,
    #[doc = "Cost, in (cost unit) per Wh"]
    #[serde(default = "defaults::generator_cost")]
    pub cost: f64,
    #[doc = "If true, the voltage magnitude is maintained at the setpoint."]
    #[serde(default)]
    pub fixed_voltage: bool,
    pub id: ComponentId,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub in_service: ::std::option::Option<InService>,
    #[doc = "If true, the voltage angle is referenced to zero."]
    #[serde(default)]
    pub is_reference: bool,
    #[doc = "Maximum real power injection in W, (generation convention)."]
    #[serde(default = "defaults::generator_p_max")]
    pub p_max: f64,
    #[doc = "Minimum real power injection in W, (generation convention). "]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub p_min: ::std::option::Option<f64>,
    #[doc = "Maximum reactive power injection in VA (generation convention)."]
    #[serde(default = "defaults::generator_q_max")]
    pub q_max: f64,
    #[doc = "Minimum reactive power injection in VA (generation convention). "]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub q_min: ::std::option::Option<f64>,
    #[serde(rename = "type")]
    pub type_: GeneratorType,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub user_data: ::std::option::Option<UserData>,
    #[doc = "Voltage magnitude setpoint in V: line to star point (lg), or line to star point times sqrt(3) (ll), according to global voltage_type (for delta wiring, line to line)"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub v_setpoint: ::std::option::Option<f64>,
    pub wiring: Wiring,
}
#[doc = "`GeneratorType`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum GeneratorType {
    Generator,
}
impl ::std::fmt::Display for GeneratorType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Generator => f.write_str("Generator"),
        }
    }
}
impl ::std::str::FromStr for GeneratorType {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Generator" => Ok(Self::Generator),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for GeneratorType {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for GeneratorType {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "maximum current per phase or conductor, in A"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct IMax(pub ::std::option::Option<f64>);
impl ::std::ops::Deref for IMax {
    type Target = ::std::option::Option<f64>;
    fn deref(&self) -> &::std::option::Option<f64> {
        &self.0
    }
}
impl ::std::convert::From<IMax> for ::std::option::Option<f64> {
    fn from(value: IMax) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<f64>> for IMax {
    fn from(value: ::std::option::Option<f64>) -> Self {
        Self(value)
    }
}
#[doc = "If false, the component is out of service"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct InService(pub bool);
impl ::std::ops::Deref for InService {
    type Target = bool;
    fn deref(&self) -> &bool {
        &self.0
    }
}
impl ::std::convert::From<InService> for bool {
    fn from(value: InService) -> Self {
        value.0
    }
}
impl ::std::convert::From<bool> for InService {
    fn from(value: bool) -> Self {
        Self(value)
    }
}
impl ::std::fmt::Display for InService {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        self.0.fmt(f)
    }
}
impl ::std::str::FromStr for InService {
    type Err = <bool as ::std::str::FromStr>::Err;
    fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
        Ok(Self(value.parse()?))
    }
}
impl ::std::convert::TryFrom<&str> for InService {
    type Error = <bool as ::std::str::FromStr>::Err;
    fn try_from(value: &str) -> ::std::result::Result<Self, Self::Error> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<String> for InService {
    type Error = <bool as ::std::str::FromStr>::Err;
    fn try_from(value: String) -> ::std::result::Result<Self, Self::Error> {
        value.parse()
    }
}
#[doc = "Network infeeder with constant voltage. It's wye connected: its connection lists its 2, 3 or 4 terminals, the last being its star point, which must be a neutral (N...) or ground (G...) (see wiring)"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Infeeder {
    pub cons: OneConnection,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub i_max: ::std::option::Option<IMax>,
    pub id: ComponentId,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub in_service: ::std::option::Option<InService>,
    #[serde(rename = "type")]
    pub type_: InfeederType,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub user_data: ::std::option::Option<UserData>,
    #[doc = "Voltage magnitude setpoint in V: line to star point (lg), or line to star point times sqrt(3) (ll), according to global voltage_type"]
    pub v_setpoint: PositiveNumber,
}
#[doc = "`InfeederType`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum InfeederType {
    Infeeder,
}
impl ::std::fmt::Display for InfeederType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Infeeder => f.write_str("Infeeder"),
        }
    }
}
impl ::std::str::FromStr for InfeederType {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Infeeder" => Ok(Self::Infeeder),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for InfeederType {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for InfeederType {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "A line. Its two connections have the same number of phases, and its k-th conductor runs between the k-th phases of the two connections. Any phase can be used, e.g. N to N for a neutral wire, N to G for a conductor grounded at one end, or G to G for a conductor grounded at both ends"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(untagged)]
pub enum Line {
    Variant0 {
        #[doc = "Total zero sequence shunt (charging) susceptance to ground (G), in S per length unit; half of it is at each end of the line. Defaults to b_chg"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        b0_chg: ::std::option::Option<f64>,
        #[doc = "Total positive sequence shunt (charging) susceptance to ground (G), in S per length unit; half of it is at each end of the line"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        b_chg: ::std::option::Option<f64>,
        cons: TwoConnections,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        i_max: ::std::option::Option<IMax>,
        id: ComponentId,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        in_service: ::std::option::Option<InService>,
        #[doc = "Line length"]
        length: f64,
        #[serde(rename = "type")]
        type_: LineVariant0Type,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        user_data: ::std::option::Option<UserData>,
        z: ComplexNumber,
        z0: ComplexNumber,
    },
    Variant1 {
        cons: TwoConnections,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        i_max: ::std::option::Option<IMax>,
        id: ComponentId,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        in_service: ::std::option::Option<InService>,
        #[doc = "Line length"]
        length: f64,
        #[serde(rename = "type")]
        type_: LineVariant1Type,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        user_data: ::std::option::Option<UserData>,
        #[doc = "Total shunt admittance matrix G + jB (mainly the line's capacitance), in S per length unit, referenced to ground (G): conductor k's shunt current is the sum over j of y_kj V_j, with voltages relative to ground. Half of it is at each end of the line"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        y_shunt_matrix: ::std::option::Option<ComplexMatrix>,
        #[doc = "Series impedance matrix, in Ohms per length unit"]
        z_matrix: ComplexMatrix,
    },
}
#[doc = "Line impedance as matrices per length unit, using a pi model, with one row and column per conductor, in the order of the conductors in the line's connections. This form can describe any conductors, e.g. a neutral wire, or an earth wire"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct LineImpedanceMatrix {
    #[doc = "Total shunt admittance matrix G + jB (mainly the line's capacitance), in S per length unit, referenced to ground (G): conductor k's shunt current is the sum over j of y_kj V_j, with voltages relative to ground. Half of it is at each end of the line"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub y_shunt_matrix: ::std::option::Option<ComplexMatrix>,
    #[doc = "Series impedance matrix, in Ohms per length unit"]
    pub z_matrix: ComplexMatrix,
}
#[doc = "Line impedance as positive and zero sequence Ohms per length unit, with optional shunt (charging) susceptances using a pi model. Negative sequence is assumed to be same as positive. This symmetric form describes the phase conductors only: any neutral and earth return are folded into the zero sequence values (z0 and b0_chg). Only the matrix form can describe other conductors, such as a neutral wire"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct LineImpedanceZZ0 {
    #[doc = "Total zero sequence shunt (charging) susceptance to ground (G), in S per length unit; half of it is at each end of the line. Defaults to b_chg"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub b0_chg: ::std::option::Option<f64>,
    #[doc = "Total positive sequence shunt (charging) susceptance to ground (G), in S per length unit; half of it is at each end of the line"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub b_chg: ::std::option::Option<f64>,
    pub z: ComplexNumber,
    pub z0: ComplexNumber,
}
#[doc = "`LineVariant0Type`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LineVariant0Type {
    Line,
}
impl ::std::fmt::Display for LineVariant0Type {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Line => f.write_str("Line"),
        }
    }
}
impl ::std::str::FromStr for LineVariant0Type {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Line" => Ok(Self::Line),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for LineVariant0Type {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for LineVariant0Type {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "`LineVariant1Type`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LineVariant1Type {
    Line,
}
impl ::std::fmt::Display for LineVariant1Type {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Line => f.write_str("Line"),
        }
    }
}
impl ::std::str::FromStr for LineVariant1Type {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Line" => Ok(Self::Line),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for LineVariant1Type {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for LineVariant1Type {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "A load, whose connection's terminals are arranged into branches according to its wiring. A load with a constant admittance (y) can also represent a shunt, e.g. an earthing impedance (wye on [N, G]) or a capacitor bank"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct Load {
    pub cons: OneConnection,
    #[doc = "Constant current component of the load in A, one value per branch (see wiring). The current has a constant magnitude, and its angle follows the voltage v across the branch, so that the power drawn is |v| i; thus i = s_nom / |v_nom| for a load drawing s_nom at voltage magnitude |v_nom|"]
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub i: ::std::vec::Vec<ComplexNumber>,
    pub id: ComponentId,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub in_service: ::std::option::Option<InService>,
    #[doc = "Complex power consumption in W, one value per branch (see wiring), can represent present or nominal consumption"]
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub s: ::std::vec::Vec<ComplexNumber>,
    #[serde(rename = "type")]
    pub type_: LoadType,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub user_data: ::std::option::Option<UserData>,
    pub wiring: Wiring,
    #[doc = "Constant admittance component of the load in S, one value per branch (see wiring). This is the physical admittance G + jB, so a load consuming real power has G > 0, and a capacitor has B > 0"]
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub y: ::std::vec::Vec<ComplexNumber>,
}
#[doc = "`LoadType`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum LoadType {
    Load,
}
impl ::std::fmt::Display for LoadType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Load => f.write_str("Load"),
        }
    }
}
impl ::std::str::FromStr for LoadType {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Load" => Ok(Self::Load),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for LoadType {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for LoadType {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "A network node (bus). Its phs lists its conductors, including ground (G...) if anything connected to it is grounded"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: ComponentId,
    #[doc = "[latitude, longitude]"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub lat_long: ::std::option::Option<TwoNumberArray>,
    #[doc = "A list of phases. A phase is one of a node's conductors, labelled by a letter giving its role, optionally followed by a number distinguishing conductors with the same role: A, B and C (e.g. A, A1, A2) are phase conductors, with the nominal angles of phases A, B and C; N (e.g. N, N1) is a neutral; and G (e.g. G, G1) is ground. Ground is a single, ideal ground: every G label at every node is the same, common ground, and a number on a G label is electrically irrelevant and would not normally be used but could in principle carry extra semantic meaning. Each phase can only appear once."]
    pub phs: ::std::vec::Vec<NodePhsItem>,
    #[serde(rename = "type")]
    pub type_: NodeType,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub user_data: ::std::option::Option<UserData>,
    #[doc = "The current voltage in V of each phase, relative to ground: one value per entry of phs, including any ground (G...) labels (whose voltage is 0)"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub v: ::std::option::Option<ComplexArray>,
    #[doc = "The base voltage in V for the node, line to line or line to ground according to global voltage_type"]
    pub v_base: PositiveNumber,
    #[doc = "Coordinates [x, y] e.g. for map datum"]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub xy: ::std::option::Option<TwoNumberArray>,
}
#[doc = "`NodePhsItem`"]
#[derive(:: serde :: Serialize, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct NodePhsItem(::std::string::String);
impl ::std::ops::Deref for NodePhsItem {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<NodePhsItem> for ::std::string::String {
    fn from(value: NodePhsItem) -> Self {
        value.0
    }
}
impl ::std::str::FromStr for NodePhsItem {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        static PATTERN: ::std::sync::LazyLock<::regress::Regex> =
            ::std::sync::LazyLock::new(|| ::regress::Regex::new("^[ABCNG][0-9]*$").unwrap());
        if PATTERN.find(value).is_none() {
            return Err("doesn't match pattern \"^[ABCNG][0-9]*$\"".into());
        }
        Ok(Self(value.to_string()))
    }
}
impl ::std::convert::TryFrom<&str> for NodePhsItem {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for NodePhsItem {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl<'de> ::serde::Deserialize<'de> for NodePhsItem {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        ::std::string::String::deserialize(deserializer)?
            .parse()
            .map_err(|e: self::error::ConversionError| <D::Error as ::serde::de::Error>::custom(e.to_string()))
    }
}
#[doc = "`NodeType`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum NodeType {
    Node,
}
impl ::std::fmt::Display for NodeType {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Node => f.write_str("Node"),
        }
    }
}
impl ::std::str::FromStr for NodeType {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Node" => Ok(Self::Node),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for NodeType {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for NodeType {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "A one element list of connections"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct OneConnection(pub [Connection; 1usize]);
impl ::std::ops::Deref for OneConnection {
    type Target = [Connection; 1usize];
    fn deref(&self) -> &[Connection; 1usize] {
        &self.0
    }
}
impl ::std::convert::From<OneConnection> for [Connection; 1usize] {
    fn from(value: OneConnection) -> Self {
        value.0
    }
}
impl ::std::convert::From<[Connection; 1usize]> for OneConnection {
    fn from(value: [Connection; 1usize]) -> Self {
        Self(value)
    }
}
#[doc = "`Phs`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Phs(pub ::std::vec::Vec<PhsItem>);
impl ::std::ops::Deref for Phs {
    type Target = ::std::vec::Vec<PhsItem>;
    fn deref(&self) -> &::std::vec::Vec<PhsItem> {
        &self.0
    }
}
impl ::std::convert::From<Phs> for ::std::vec::Vec<PhsItem> {
    fn from(value: Phs) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::vec::Vec<PhsItem>> for Phs {
    fn from(value: ::std::vec::Vec<PhsItem>) -> Self {
        Self(value)
    }
}
#[doc = "`PhsItem`"]
#[derive(:: serde :: Serialize, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(transparent)]
pub struct PhsItem(::std::string::String);
impl ::std::ops::Deref for PhsItem {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<PhsItem> for ::std::string::String {
    fn from(value: PhsItem) -> Self {
        value.0
    }
}
impl ::std::str::FromStr for PhsItem {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        static PATTERN: ::std::sync::LazyLock<::regress::Regex> =
            ::std::sync::LazyLock::new(|| ::regress::Regex::new("^[ABCNG][0-9]*$").unwrap());
        if PATTERN.find(value).is_none() {
            return Err("doesn't match pattern \"^[ABCNG][0-9]*$\"".into());
        }
        Ok(Self(value.to_string()))
    }
}
impl ::std::convert::TryFrom<&str> for PhsItem {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for PhsItem {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl<'de> ::serde::Deserialize<'de> for PhsItem {
    fn deserialize<D>(deserializer: D) -> ::std::result::Result<Self, D::Error>
    where
        D: ::serde::Deserializer<'de>,
    {
        ::std::string::String::deserialize(deserializer)?
            .parse()
            .map_err(|e: self::error::ConversionError| <D::Error as ::serde::de::Error>::custom(e.to_string()))
    }
}
#[doc = "A positive number"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct PositiveNumber(pub f64);
impl ::std::ops::Deref for PositiveNumber {
    type Target = f64;
    fn deref(&self) -> &f64 {
        &self.0
    }
}
impl ::std::convert::From<PositiveNumber> for f64 {
    fn from(value: PositiveNumber) -> Self {
        value.0
    }
}
impl ::std::convert::From<f64> for PositiveNumber {
    fn from(value: f64) -> Self {
        Self(value)
    }
}
impl ::std::fmt::Display for PositiveNumber {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        self.0.fmt(f)
    }
}
impl ::std::str::FromStr for PositiveNumber {
    type Err = <f64 as ::std::str::FromStr>::Err;
    fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
        Ok(Self(value.parse()?))
    }
}
impl ::std::convert::TryFrom<&str> for PositiveNumber {
    type Error = <f64 as ::std::str::FromStr>::Err;
    fn try_from(value: &str) -> ::std::result::Result<Self, Self::Error> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<String> for PositiveNumber {
    type Error = <f64 as ::std::str::FromStr>::Err;
    fn try_from(value: String) -> ::std::result::Result<Self, Self::Error> {
        value.parse()
    }
}
#[doc = "Tap changer for a Transformer"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
pub struct TapChanger {
    #[serde(default = "defaults::tap_changer_ctrl")]
    pub ctrl: TapChangerCtrl,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub delay_seconds: ::std::option::Option<f64>,
    #[serde(default)]
    pub indep_taps: bool,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub ldc_impedance: ::std::option::Option<ComplexNumber>,
    pub voltage_range: ::std::vec::Vec<PositiveNumber>,
    pub winding_idx: TapChangerWindingIdx,
    pub winding_side: TapChangerWindingSide,
}
#[doc = "`TapChangerCtrl`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TapChangerCtrl {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "manual")]
    Manual,
}
impl ::std::fmt::Display for TapChangerCtrl {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Auto => f.write_str("auto"),
            Self::Manual => f.write_str("manual"),
        }
    }
}
impl ::std::str::FromStr for TapChangerCtrl {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "auto" => Ok(Self::Auto),
            "manual" => Ok(Self::Manual),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for TapChangerCtrl {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for TapChangerCtrl {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::default::Default for TapChangerCtrl {
    fn default() -> Self {
        TapChangerCtrl::Auto
    }
}
#[doc = "`TapChangerWindingIdx`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(untagged)]
pub enum TapChangerWindingIdx {
    Integer(u64),
    String(::std::string::String),
}
impl ::std::fmt::Display for TapChangerWindingIdx {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            Self::Integer(x) => x.fmt(f),
            Self::String(x) => x.fmt(f),
        }
    }
}
impl ::std::convert::From<u64> for TapChangerWindingIdx {
    fn from(value: u64) -> Self {
        Self::Integer(value)
    }
}
#[doc = "`TapChangerWindingSide`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TapChangerWindingSide {
    #[serde(rename = "primary")]
    Primary,
    #[serde(rename = "secondary")]
    Secondary,
}
impl ::std::fmt::Display for TapChangerWindingSide {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Primary => f.write_str("primary"),
            Self::Secondary => f.write_str("secondary"),
        }
    }
}
impl ::std::str::FromStr for TapChangerWindingSide {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "primary" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for TapChangerWindingSide {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for TapChangerWindingSide {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "Are taps on the primary or secondary side?"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TapSide {
    #[serde(rename = "primary")]
    Primary,
    #[serde(rename = "secondary")]
    Secondary,
}
impl ::std::fmt::Display for TapSide {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Primary => f.write_str("primary"),
            Self::Secondary => f.write_str("secondary"),
        }
    }
}
impl ::std::str::FromStr for TapSide {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "primary" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for TapSide {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for TapSide {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "A transformer, with a connection for each side. A delta winding's connection lists its 2 or 3 terminals; a wye winding's lists its 2, 3 or 4 terminals, the last being its star point, which must be a neutral (N...) or ground (G...), whether or not the neutral is brought out (see wiring)"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(untagged)]
pub enum Transformer {
    Variant0 {
        cons: TwoConnections,
        id: ComponentId,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        in_service: ::std::option::Option<InService>,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        n_winding_pairs: ::std::option::Option<PositiveNumber>,
        nom_turns_ratio: ComplexNumber,
        #[doc = "Maximum apparent power, in VA"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        s_max: ::std::option::Option<f64>,
        #[doc = "Specification of a transformer's tap changer, if present"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_changer: ::std::option::Option<TapChanger>,
        #[doc = "tap_factor x nom_turns_ratio is added to the turns ratio every time the tap increases by 1"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_factor: ::std::option::Option<f64>,
        #[doc = "Tap range, [min_tap, max_tap]"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_range: ::std::option::Option<TwoNumberArray>,
        #[doc = "Are taps on the primary or secondary side?"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_side: ::std::option::Option<TapSide>,
        #[doc = "Tap settings, one per winding pair"]
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        taps: ::std::vec::Vec<f64>,
        #[serde(rename = "type")]
        type_: TransformerVariant0Type,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        user_data: ::std::option::Option<UserData>,
        v_winding_base: TwoPositiveNumberArray,
        #[doc = "Vector group, e.g. Dyn11: the primary and secondary winding types (D, Y or Z) and the clock number. An n after a wye or zigzag winding indicates that its neutral is brought out; it's informational only"]
        vector_group: ::std::string::String,
        #[doc = "Series (leakage) impedance of each primary winding, in Ohms, at the winding's own terminals (i.e. not referred to the secondary; phase to phase for a delta winding), at the principal (zero) tap. It doesn't change with the tap position: taps only change the turns ratio. The impedance can be split between z_p and z_s in any way (e.g. all in one of them): at least one of them is required, and a missing one is zero"]
        z_p: ComplexNumber,
    },
    Variant1 {
        cons: TwoConnections,
        id: ComponentId,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        in_service: ::std::option::Option<InService>,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        n_winding_pairs: ::std::option::Option<PositiveNumber>,
        nom_turns_ratio: ComplexNumber,
        #[doc = "Maximum apparent power, in VA"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        s_max: ::std::option::Option<f64>,
        #[doc = "Specification of a transformer's tap changer, if present"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_changer: ::std::option::Option<TapChanger>,
        #[doc = "tap_factor x nom_turns_ratio is added to the turns ratio every time the tap increases by 1"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_factor: ::std::option::Option<f64>,
        #[doc = "Tap range, [min_tap, max_tap]"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_range: ::std::option::Option<TwoNumberArray>,
        #[doc = "Are taps on the primary or secondary side?"]
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        tap_side: ::std::option::Option<TapSide>,
        #[doc = "Tap settings, one per winding pair"]
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        taps: ::std::vec::Vec<f64>,
        #[serde(rename = "type")]
        type_: TransformerVariant1Type,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        user_data: ::std::option::Option<UserData>,
        v_winding_base: TwoPositiveNumberArray,
        #[doc = "Vector group, e.g. Dyn11: the primary and secondary winding types (D, Y or Z) and the clock number. An n after a wye or zigzag winding indicates that its neutral is brought out; it's informational only"]
        vector_group: ::std::string::String,
        #[doc = "Series (leakage) impedance of each secondary winding, in Ohms, at the winding's own terminals (i.e. not referred to the primary; phase to phase for a delta winding), at the principal (zero) tap. It doesn't change with the tap position: taps only change the turns ratio. The impedance can be split between z_p and z_s in any way (e.g. all in one of them): at least one of them is required, and a missing one is zero"]
        z_s: ComplexNumber,
    },
}
#[doc = "`TransformerVariant0Type`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TransformerVariant0Type {
    Transformer,
}
impl ::std::fmt::Display for TransformerVariant0Type {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Transformer => f.write_str("Transformer"),
        }
    }
}
impl ::std::str::FromStr for TransformerVariant0Type {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Transformer" => Ok(Self::Transformer),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for TransformerVariant0Type {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for TransformerVariant0Type {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "`TransformerVariant1Type`"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum TransformerVariant1Type {
    Transformer,
}
impl ::std::fmt::Display for TransformerVariant1Type {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Transformer => f.write_str("Transformer"),
        }
    }
}
impl ::std::str::FromStr for TransformerVariant1Type {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "Transformer" => Ok(Self::Transformer),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for TransformerVariant1Type {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for TransformerVariant1Type {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = "An array containing two complex numbers"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TwoComplexNumberArray(pub [ComplexNumber; 2usize]);
impl ::std::ops::Deref for TwoComplexNumberArray {
    type Target = [ComplexNumber; 2usize];
    fn deref(&self) -> &[ComplexNumber; 2usize] {
        &self.0
    }
}
impl ::std::convert::From<TwoComplexNumberArray> for [ComplexNumber; 2usize] {
    fn from(value: TwoComplexNumberArray) -> Self {
        value.0
    }
}
impl ::std::convert::From<[ComplexNumber; 2usize]> for TwoComplexNumberArray {
    fn from(value: [ComplexNumber; 2usize]) -> Self {
        Self(value)
    }
}
#[doc = "A two element list of connections"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TwoConnections(pub [Connection; 2usize]);
impl ::std::ops::Deref for TwoConnections {
    type Target = [Connection; 2usize];
    fn deref(&self) -> &[Connection; 2usize] {
        &self.0
    }
}
impl ::std::convert::From<TwoConnections> for [Connection; 2usize] {
    fn from(value: TwoConnections) -> Self {
        value.0
    }
}
impl ::std::convert::From<[Connection; 2usize]> for TwoConnections {
    fn from(value: [Connection; 2usize]) -> Self {
        Self(value)
    }
}
#[doc = "An array containing two numbers"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TwoNumberArray(pub [f64; 2usize]);
impl ::std::ops::Deref for TwoNumberArray {
    type Target = [f64; 2usize];
    fn deref(&self) -> &[f64; 2usize] {
        &self.0
    }
}
impl ::std::convert::From<TwoNumberArray> for [f64; 2usize] {
    fn from(value: TwoNumberArray) -> Self {
        value.0
    }
}
impl ::std::convert::From<[f64; 2usize]> for TwoNumberArray {
    fn from(value: [f64; 2usize]) -> Self {
        Self(value)
    }
}
#[doc = "A list of connections with at least 2 elements"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TwoOrMoreConnections(pub ::std::vec::Vec<Connection>);
impl ::std::ops::Deref for TwoOrMoreConnections {
    type Target = ::std::vec::Vec<Connection>;
    fn deref(&self) -> &::std::vec::Vec<Connection> {
        &self.0
    }
}
impl ::std::convert::From<TwoOrMoreConnections> for ::std::vec::Vec<Connection> {
    fn from(value: TwoOrMoreConnections) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::vec::Vec<Connection>> for TwoOrMoreConnections {
    fn from(value: ::std::vec::Vec<Connection>) -> Self {
        Self(value)
    }
}
#[doc = "An array containing two positive numbers"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TwoPositiveNumberArray(pub [PositiveNumber; 2usize]);
impl ::std::ops::Deref for TwoPositiveNumberArray {
    type Target = [PositiveNumber; 2usize];
    fn deref(&self) -> &[PositiveNumber; 2usize] {
        &self.0
    }
}
impl ::std::convert::From<TwoPositiveNumberArray> for [PositiveNumber; 2usize] {
    fn from(value: TwoPositiveNumberArray) -> Self {
        value.0
    }
}
impl ::std::convert::From<[PositiveNumber; 2usize]> for TwoPositiveNumberArray {
    fn from(value: [PositiveNumber; 2usize]) -> Self {
        Self(value)
    }
}
#[doc = "Non-e-json annotations"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct UserData(pub ::serde_json::Map<::std::string::String, ::serde_json::Value>);
impl ::std::ops::Deref for UserData {
    type Target = ::serde_json::Map<::std::string::String, ::serde_json::Value>;
    fn deref(&self) -> &::serde_json::Map<::std::string::String, ::serde_json::Value> {
        &self.0
    }
}
impl ::std::convert::From<UserData> for ::serde_json::Map<::std::string::String, ::serde_json::Value> {
    fn from(value: UserData) -> Self {
        value.0
    }
}
impl ::std::convert::From<::serde_json::Map<::std::string::String, ::serde_json::Value>> for UserData {
    fn from(value: ::serde_json::Map<::std::string::String, ::serde_json::Value>) -> Self {
        Self(value)
    }
}
#[doc = "How a component's terminals (the phases in its connection, in order) are arranged into branches. A branch is a two-terminal path inside the component, e.g. each arm of a wye or delta load; a component's per-branch values have one value per branch. Wye has 2, 3 or 4 terminals, the last being the star point, which must be a neutral (N...) or ground (G...), with branches [1->2], [1->3, 2->3] or [1->4, 2->4, 3->4]; delta has 2 or 3 terminals, with branches [1->2] or [1->2, 2->3, 3->1]"]
#[derive(:: serde :: Deserialize, :: serde :: Serialize, Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Wiring {
    #[serde(rename = "delta")]
    Delta,
    #[serde(rename = "wye")]
    Wye,
}
impl ::std::fmt::Display for Wiring {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match *self {
            Self::Delta => f.write_str("delta"),
            Self::Wye => f.write_str("wye"),
        }
    }
}
impl ::std::str::FromStr for Wiring {
    type Err = self::error::ConversionError;
    fn from_str(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        match value {
            "delta" => Ok(Self::Delta),
            "wye" => Ok(Self::Wye),
            _ => Err("invalid value".into()),
        }
    }
}
impl ::std::convert::TryFrom<&str> for Wiring {
    type Error = self::error::ConversionError;
    fn try_from(value: &str) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
impl ::std::convert::TryFrom<::std::string::String> for Wiring {
    type Error = self::error::ConversionError;
    fn try_from(value: ::std::string::String) -> ::std::result::Result<Self, self::error::ConversionError> {
        value.parse()
    }
}
#[doc = " Generation of default values for serde."]
pub mod defaults {
    pub(super) fn generator_cost() -> f64 {
        0_f64
    }
    pub(super) fn generator_p_max() -> f64 {
        0_f64
    }
    pub(super) fn generator_q_max() -> f64 {
        0_f64
    }
    pub(super) fn tap_changer_ctrl() -> super::TapChangerCtrl {
        super::TapChangerCtrl::Auto
    }
}
#[doc = " Error types."]
pub mod error {
    #[doc = r" Error from a `TryFrom` or `FromStr` implementation."]
    pub struct ConversionError(::std::borrow::Cow<'static, str>);
    impl ::std::error::Error for ConversionError {}
    impl ::std::fmt::Display for ConversionError {
        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> Result<(), ::std::fmt::Error> {
            ::std::fmt::Display::fmt(&self.0, f)
        }
    }
    impl ::std::fmt::Debug for ConversionError {
        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> Result<(), ::std::fmt::Error> {
            ::std::fmt::Debug::fmt(&self.0, f)
        }
    }
    impl From<&'static str> for ConversionError {
        fn from(value: &'static str) -> Self {
            Self(value.into())
        }
    }
    impl From<String> for ConversionError {
        fn from(value: String) -> Self {
            Self(value.into())
        }
    }
}
