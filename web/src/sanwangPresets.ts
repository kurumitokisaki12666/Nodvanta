export type SanwangCityId = 'guangzhou' | 'shanghai' | 'beijing' | 'chengdu' | 'custom'

export type CarrierPresetOption = {
  ip: string
  asn: string
  labelZh: string
  labelEn: string
}

export type SanwangCityBundle = {
  id: Exclude<SanwangCityId, 'custom'>
  v4: { ct: string; cu: string; cm: string }
  v6: { ct: string; cu: string; cm: string }
  backupsV4: {
    ct: CarrierPresetOption[]
    cu: CarrierPresetOption[]
    cm: CarrierPresetOption[]
  }
  backupsV6: {
    ct: CarrierPresetOption[]
    cu: CarrierPresetOption[]
    cm: CarrierPresetOption[]
  }
}

/**
 * Verified same-city three-carrier bundles (2026-12-21).
 * Every listed IP passed BOTH:
 *   1. RIPEstat BGP ASN ownership check in the same city/metro (never Anycast DNS)
 *   2. Live overseas ICMP / ICMPv6 reachability (0% loss)
 * Missing IPv6 slots are intentionally empty ("") — never substituted with another city.
 */
export const SANWANG_CITY_BUNDLES: SanwangCityBundle[] = [
  {
    id: 'guangzhou',
    v4: {
      ct: '202.96.128.86',
      cu: '210.21.4.130',
      cm: '211.136.192.6',
    },
    v6: {
      ct: '240e:1f:1::1',
      cu: '',
      cm: '2409:8057:5c00:30::6',
    },
    backupsV4: {
      ct: [
        { ip: '202.96.128.86', asn: 'AS4134', labelZh: '广州电信 202.96.128.86', labelEn: 'Guangzhou CT 202.96.128.86' },
        { ip: '202.96.128.166', asn: 'AS4134', labelZh: '广州电信备 202.96.128.166', labelEn: 'Guangzhou CT #2 202.96.128.166' },
        { ip: '202.96.134.133', asn: 'AS4134', labelZh: '深圳电信 202.96.134.133', labelEn: 'Shenzhen CT 202.96.134.133' },
      ],
      cu: [
        { ip: '210.21.4.130', asn: 'AS17622', labelZh: '广州联通 210.21.4.130', labelEn: 'Guangzhou CU 210.21.4.130' },
        { ip: '210.21.196.6', asn: 'AS17623', labelZh: '深圳联通 210.21.196.6', labelEn: 'Shenzhen CU 210.21.196.6' },
      ],
      cm: [
        { ip: '211.136.192.6', asn: 'AS56040', labelZh: '广东移动 211.136.192.6', labelEn: 'Guangdong CM 211.136.192.6' },
        { ip: '211.137.96.205', asn: 'AS9808', labelZh: '广州移动备 211.137.96.205', labelEn: 'Guangzhou CM #2 211.137.96.205' },
      ],
    },
    backupsV6: {
      ct: [
        { ip: '240e:1f:1::1', asn: 'AS58543', labelZh: '广东电信 v6 240e:1f:1::1', labelEn: 'Guangdong CT v6 240e:1f:1::1' },
        { ip: '240e:1f:1::33', asn: 'AS58543', labelZh: '广东电信 v6 备 240e:1f:1::33', labelEn: 'Guangdong CT v6 #2 240e:1f:1::33' },
      ],
      cu: [],
      cm: [
        { ip: '2409:8057:5c00:30::6', asn: 'AS56040', labelZh: '广东移动 v6 2409:8057:5c00:30::6', labelEn: 'Guangdong CM v6 2409:8057:5c00:30::6' },
      ],
    },
  },
  {
    id: 'shanghai',
    v4: {
      ct: '202.96.209.5',
      cu: '112.65.63.1',
      cm: '211.136.112.50',
    },
    v6: {
      ct: '',
      cu: '2408:8000:9000:20e6::b7',
      cm: '2409:801e:5c03:2000::207',
    },
    backupsV4: {
      ct: [
        { ip: '202.96.209.5', asn: 'AS4812', labelZh: '上海电信 202.96.209.5', labelEn: 'Shanghai CT 202.96.209.5' },
        { ip: '202.96.209.133', asn: 'AS4812', labelZh: '上海电信备 202.96.209.133', labelEn: 'Shanghai CT #2 202.96.209.133' },
      ],
      cu: [
        { ip: '112.65.63.1', asn: 'AS17621', labelZh: '上海联通 112.65.63.1', labelEn: 'Shanghai CU 112.65.63.1' },
        { ip: '210.22.97.1', asn: 'AS17621', labelZh: '上海联通备 210.22.97.1', labelEn: 'Shanghai CU #2 210.22.97.1' },
      ],
      cm: [
        { ip: '211.136.112.50', asn: 'AS24400', labelZh: '上海移动 211.136.112.50', labelEn: 'Shanghai CM 211.136.112.50' },
        { ip: '211.136.150.66', asn: 'AS24400', labelZh: '上海移动备 211.136.150.66', labelEn: 'Shanghai CM #2 211.136.150.66' },
      ],
    },
    backupsV6: {
      ct: [],
      cu: [
        { ip: '2408:8000:9000:20e6::b7', asn: 'AS17621', labelZh: '上海联通 v6 2408:8000:9000:20e6::b7', labelEn: 'Shanghai CU v6 2408:8000:9000:20e6::b7' },
      ],
      cm: [
        { ip: '2409:801e:5c03:2000::207', asn: 'AS24400', labelZh: '上海移动 v6 2409:801e:5c03:2000::207', labelEn: 'Shanghai CM v6 2409:801e:5c03:2000::207' },
        { ip: '2409:801e::1', asn: 'AS24400', labelZh: '上海移动 v6 备 2409:801e::1', labelEn: 'Shanghai CM v6 #2 2409:801e::1' },
      ],
    },
  },
  {
    id: 'beijing',
    v4: {
      ct: '180.149.128.1',
      cu: '202.106.50.1',
      cm: '221.130.33.52',
    },
    v6: {
      ct: '2404:1c80::1',
      cu: '2408:8000:1100::2',
      cm: '',
    },
    backupsV4: {
      ct: [
        { ip: '180.149.128.1', asn: 'AS23724', labelZh: '北京电信 180.149.128.1', labelEn: 'Beijing CT 180.149.128.1' },
        { ip: '106.37.67.1', asn: 'AS4847', labelZh: '北京电信备 106.37.67.1', labelEn: 'Beijing CT #2 106.37.67.1' },
        { ip: '36.110.1.1', asn: 'AS4847', labelZh: '北京电信备2 36.110.1.1', labelEn: 'Beijing CT #3 36.110.1.1' },
      ],
      cu: [
        { ip: '202.106.50.1', asn: 'AS4808', labelZh: '北京联通 202.106.50.1', labelEn: 'Beijing CU 202.106.50.1' },
        { ip: '123.125.81.6', asn: 'AS4808', labelZh: '北京联通备 123.125.81.6', labelEn: 'Beijing CU #2 123.125.81.6' },
      ],
      cm: [
        { ip: '221.130.33.52', asn: 'AS56048', labelZh: '北京移动 221.130.33.52', labelEn: 'Beijing CM 221.130.33.52' },
        { ip: '221.130.33.60', asn: 'AS56048', labelZh: '北京移动备 221.130.33.60', labelEn: 'Beijing CM #2 221.130.33.60' },
        { ip: '221.179.155.161', asn: 'AS56048', labelZh: '北京移动备2 221.179.155.161', labelEn: 'Beijing CM #3 221.179.155.161' },
      ],
    },
    backupsV6: {
      ct: [
        { ip: '2404:1c80::1', asn: 'AS4847', labelZh: '北京电信 v6 2404:1c80::1', labelEn: 'Beijing CT v6 2404:1c80::1' },
      ],
      cu: [
        { ip: '2408:8000:1100::2', asn: 'AS4808', labelZh: '北京联通 v6 2408:8000:1100::2', labelEn: 'Beijing CU v6 2408:8000:1100::2' },
      ],
      cm: [],
    },
  },
  {
    id: 'chengdu',
    v4: {
      ct: '61.139.2.69',
      cu: '119.6.6.6',
      cm: '223.87.255.1',
    },
    v6: {
      ct: '',
      cu: '2408:8662::1',
      cm: '2409:8c62:e10:10::1',
    },
    backupsV4: {
      ct: [
        { ip: '61.139.2.69', asn: 'AS4134', labelZh: '成都电信 61.139.2.69', labelEn: 'Chengdu CT 61.139.2.69' },
        { ip: '118.123.1.1', asn: 'AS4134', labelZh: '成都电信备 118.123.1.1', labelEn: 'Chengdu CT #2 118.123.1.1' },
        { ip: '218.6.200.139', asn: 'AS4134', labelZh: '成都电信备2 218.6.200.139', labelEn: 'Chengdu CT #3 218.6.200.139' },
      ],
      cu: [
        { ip: '119.6.6.6', asn: 'AS4837', labelZh: '成都联通 119.6.6.6', labelEn: 'Chengdu CU 119.6.6.6' },
      ],
      cm: [
        { ip: '223.87.255.1', asn: 'AS9808', labelZh: '成都移动 223.87.255.1', labelEn: 'Chengdu CM 223.87.255.1' },
        { ip: '117.176.1.1', asn: 'AS9808', labelZh: '成都移动备 117.176.1.1', labelEn: 'Chengdu CM #2 117.176.1.1' },
      ],
    },
    backupsV6: {
      ct: [],
      cu: [
        { ip: '2408:8662::1', asn: 'AS4837', labelZh: '成都联通 v6 2408:8662::1', labelEn: 'Chengdu CU v6 2408:8662::1' },
      ],
      cm: [
        { ip: '2409:8c62:e10:10::1', asn: 'AS139080', labelZh: '四川移动 v6 2409:8c62:e10:10::1', labelEn: 'Sichuan CM v6 2409:8c62:e10:10::1' },
      ],
    },
  },
]

export function findCityBundle(id: string): SanwangCityBundle | undefined {
  return SANWANG_CITY_BUNDLES.find((b) => b.id === id)
}

export const ALL_VERIFIED_V4_PRESETS = {
  ct: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.ct),
  cu: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.cu),
  cm: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.cm),
}

export const ALL_VERIFIED_V6_PRESETS = {
  ct: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.ct),
  cu: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.cu),
  cm: SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.cm),
}
