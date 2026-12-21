export type SanwangRegionId = 'south' | 'east' | 'north' | 'central' | 'southwest' | 'northwest'

export type SanwangCityId =
  | 'guangzhou'
  | 'shenzhen'
  | 'fuzhou'
  | 'shanghai'
  | 'hangzhou'
  | 'nanjing'
  | 'beijing'
  | 'tianjin'
  | 'zhengzhou'
  | 'wuhan'
  | 'changsha'
  | 'chengdu'
  | 'chongqing'
  | 'xian'
  | 'custom'

export type CarrierPresetOption = {
  ip: string
  asn: string
  labelZh: string
  labelEn: string
}

export type SanwangCityBundle = {
  id: Exclude<SanwangCityId, 'custom'>
  region: SanwangRegionId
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
 * 14 verified same-city three-carrier bundles (2026-12-21).
 * Every listed IP passed BOTH RIPEstat BGP ASN ownership check in the same city/metro
 * AND live overseas ICMP / ICMPv6 reachability. Unavailable slots remain "" (never cross-city substituted).
 */
export const SANWANG_CITY_BUNDLES: SanwangCityBundle[] = [
  {
    id: 'guangzhou',
    region: 'south',
    v4: { ct: '202.96.128.86', cu: '210.21.4.130', cm: '211.136.192.6' },
    v6: { ct: '240e:1f:1::1', cu: '', cm: '2409:8057:5c00:30::6' },
    backupsV4: {
      ct: [
        { ip: '202.96.128.86', asn: 'AS4134', labelZh: '广州电信 202.96.128.86', labelEn: 'Guangzhou CT 202.96.128.86' },
        { ip: '202.96.128.166', asn: 'AS4134', labelZh: '广州电信备 202.96.128.166', labelEn: 'Guangzhou CT #2 202.96.128.166' },
      ],
      cu: [
        { ip: '210.21.4.130', asn: 'AS17622', labelZh: '广州联通 210.21.4.130', labelEn: 'Guangzhou CU 210.21.4.130' },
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
    id: 'shenzhen',
    region: 'south',
    v4: { ct: '202.96.134.133', cu: '210.21.196.6', cm: '120.197.1.1' },
    v6: { ct: '240e:1f:1::33', cu: '', cm: '2409:8057:5c00:30::6' },
    backupsV4: {
      ct: [
        { ip: '202.96.134.133', asn: 'AS4134', labelZh: '深圳电信 202.96.134.133', labelEn: 'Shenzhen CT 202.96.134.133' },
        { ip: '202.96.134.33', asn: 'AS4134', labelZh: '深圳电信备 202.96.134.33', labelEn: 'Shenzhen CT #2 202.96.134.33' },
      ],
      cu: [
        { ip: '210.21.196.6', asn: 'AS17623', labelZh: '深圳联通 210.21.196.6', labelEn: 'Shenzhen CU 210.21.196.6' },
      ],
      cm: [
        { ip: '120.197.1.1', asn: 'AS9808', labelZh: '深圳/广东移动 120.197.1.1', labelEn: 'Shenzhen CM 120.197.1.1' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'fuzhou',
    region: 'south',
    v4: { ct: '218.85.157.99', cu: '112.111.1.1', cm: '211.138.151.161' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [
        { ip: '218.85.157.99', asn: 'AS4134', labelZh: '福州电信 218.85.157.99', labelEn: 'Fuzhou CT 218.85.157.99' },
        { ip: '218.85.152.99', asn: 'AS4134', labelZh: '福建电信备 218.85.152.99', labelEn: 'Fujian CT #2 218.85.152.99' },
      ],
      cu: [
        { ip: '112.111.1.1', asn: 'AS4837', labelZh: '福州联通 112.111.1.1', labelEn: 'Fuzhou CU 112.111.1.1' },
      ],
      cm: [
        { ip: '211.138.151.161', asn: 'AS9808', labelZh: '福建移动 211.138.151.161', labelEn: 'Fujian CM 211.138.151.161' },
        { ip: '211.138.156.66', asn: 'AS9808', labelZh: '福建移动备 211.138.156.66', labelEn: 'Fujian CM #2 211.138.156.66' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'shanghai',
    region: 'east',
    v4: { ct: '202.96.209.5', cu: '112.65.63.1', cm: '211.136.112.50' },
    v6: { ct: '', cu: '2408:8000:9000:20e6::b7', cm: '2409:801e:5c03:2000::207' },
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
    id: 'hangzhou',
    region: 'east',
    v4: { ct: '60.191.1.1', cu: '221.12.1.227', cm: '112.17.1.1' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [
        { ip: '60.191.1.1', asn: 'AS4134', labelZh: '杭州电信 60.191.1.1', labelEn: 'Hangzhou CT 60.191.1.1' },
        { ip: '115.236.1.1', asn: 'AS4134', labelZh: '杭州电信备 115.236.1.1', labelEn: 'Hangzhou CT #2 115.236.1.1' },
      ],
      cu: [
        { ip: '221.12.1.227', asn: 'AS4837', labelZh: '杭州联通 221.12.1.227', labelEn: 'Hangzhou CU 221.12.1.227' },
        { ip: '221.12.33.227', asn: 'AS4837', labelZh: '杭州联通备 221.12.33.227', labelEn: 'Hangzhou CU #2 221.12.33.227' },
      ],
      cm: [
        { ip: '112.17.1.1', asn: 'AS56041', labelZh: '杭州移动 112.17.1.1', labelEn: 'Hangzhou CM 112.17.1.1' },
        { ip: '211.140.13.188', asn: 'AS56041', labelZh: '浙江移动备 211.140.13.188', labelEn: 'Zhejiang CM #2 211.140.13.188' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'nanjing',
    region: 'east',
    v4: { ct: '218.2.2.2', cu: '122.96.1.1', cm: '223.112.1.1' },
    v6: { ct: '240e:e9:6002::2', cu: '', cm: '' },
    backupsV4: {
      ct: [
        { ip: '218.2.2.2', asn: 'AS4134', labelZh: '南京电信 218.2.2.2', labelEn: 'Nanjing CT 218.2.2.2' },
        { ip: '61.147.37.1', asn: 'AS4134', labelZh: '江苏电信备 61.147.37.1', labelEn: 'Jiangsu CT #2 61.147.37.1' },
      ],
      cu: [
        { ip: '122.96.1.1', asn: 'AS4837', labelZh: '南京联通 122.96.1.1', labelEn: 'Nanjing CU 122.96.1.1' },
        { ip: '153.3.1.1', asn: 'AS4837', labelZh: '南京联通备 153.3.1.1', labelEn: 'Nanjing CU #2 153.3.1.1' },
      ],
      cm: [
        { ip: '223.112.1.1', asn: 'AS56046', labelZh: '南京移动 223.112.1.1', labelEn: 'Nanjing CM 223.112.1.1' },
        { ip: '221.131.143.69', asn: 'AS56046', labelZh: '江苏移动备 221.131.143.69', labelEn: 'Jiangsu CM #2 221.131.143.69' },
      ],
    },
    backupsV6: {
      ct: [
        { ip: '240e:e9:6002::2', asn: 'AS134756', labelZh: '南京电信 v6 240e:e9:6002::2', labelEn: 'Nanjing CT v6 240e:e9:6002::2' },
        { ip: '240e:1a:100::1', asn: 'AS23650', labelZh: '江苏电信 v6 240e:1a:100::1', labelEn: 'Jiangsu CT v6 240e:1a:100::1' },
      ],
      cu: [],
      cm: [],
    },
  },
  {
    id: 'beijing',
    region: 'north',
    v4: { ct: '180.149.128.1', cu: '202.106.50.1', cm: '221.130.33.52' },
    v6: { ct: '2404:1c80::1', cu: '2408:8000:1100::2', cm: '' },
    backupsV4: {
      ct: [
        { ip: '180.149.128.1', asn: 'AS23724', labelZh: '北京电信 180.149.128.1', labelEn: 'Beijing CT 180.149.128.1' },
        { ip: '106.37.67.1', asn: 'AS4847', labelZh: '北京电信备 106.37.67.1', labelEn: 'Beijing CT #2 106.37.67.1' },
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
    id: 'tianjin',
    region: 'north',
    v4: { ct: '123.150.1.1', cu: '60.28.1.1', cm: '211.137.160.5' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [{ ip: '123.150.1.1', asn: 'AS17638', labelZh: '天津电信 123.150.1.1', labelEn: 'Tianjin CT 123.150.1.1' }],
      cu: [{ ip: '60.28.1.1', asn: 'AS4837', labelZh: '天津联通 60.28.1.1', labelEn: 'Tianjin CU 60.28.1.1' }],
      cm: [
        { ip: '211.137.160.5', asn: 'AS38019', labelZh: '天津移动 211.137.160.5', labelEn: 'Tianjin CM 211.137.160.5' },
        { ip: '211.137.160.185', asn: 'AS38019', labelZh: '天津移动备 211.137.160.185', labelEn: 'Tianjin CM #2 211.137.160.185' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'zhengzhou',
    region: 'central',
    v4: { ct: '222.88.88.88', cu: '125.46.1.1', cm: '211.138.30.66' },
    v6: { ct: '', cu: '', cm: '2409:8088::a' },
    backupsV4: {
      ct: [
        { ip: '222.88.88.88', asn: 'AS4134', labelZh: '郑州电信 222.88.88.88', labelEn: 'Zhengzhou CT 222.88.88.88' },
        { ip: '222.85.85.85', asn: 'AS4134', labelZh: '河南电信备 222.85.85.85', labelEn: 'Henan CT #2 222.85.85.85' },
      ],
      cu: [
        { ip: '125.46.1.1', asn: 'AS4837', labelZh: '郑州联通 125.46.1.1', labelEn: 'Zhengzhou CU 125.46.1.1' },
        { ip: '61.163.1.1', asn: 'AS4837', labelZh: '河南联通备 61.163.1.1', labelEn: 'Henan CU #2 61.163.1.1' },
      ],
      cm: [
        { ip: '211.138.30.66', asn: 'AS24445', labelZh: '郑州移动 211.138.30.66', labelEn: 'Zhengzhou CM 211.138.30.66' },
        { ip: '211.138.24.66', asn: 'AS24445', labelZh: '河南移动备 211.138.24.66', labelEn: 'Henan CM #2 211.138.24.66' },
      ],
    },
    backupsV6: {
      ct: [],
      cu: [],
      cm: [
        { ip: '2409:8088::a', asn: 'AS24445', labelZh: '河南移动 v6 2409:8088::a', labelEn: 'Henan CM v6 2409:8088::a' },
        { ip: '2409:8088::b', asn: 'AS24445', labelZh: '河南移动 v6 备 2409:8088::b', labelEn: 'Henan CM v6 #2 2409:8088::b' },
      ],
    },
  },
  {
    id: 'wuhan',
    region: 'central',
    v4: { ct: '202.103.24.68', cu: '', cm: '211.137.58.20' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [{ ip: '202.103.24.68', asn: 'AS137266', labelZh: '武汉电信 202.103.24.68', labelEn: 'Wuhan CT 202.103.24.68' }],
      cu: [],
      cm: [
        { ip: '211.137.58.20', asn: 'AS9808', labelZh: '湖北移动 211.137.58.20', labelEn: 'Hubei CM 211.137.58.20' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'changsha',
    region: 'central',
    v4: { ct: '', cu: '58.20.127.238', cm: '211.142.211.124' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [],
      cu: [
        { ip: '58.20.127.238', asn: 'AS4837', labelZh: '长沙联通 58.20.127.238', labelEn: 'Changsha CU 58.20.127.238' },
        { ip: '58.20.127.170', asn: 'AS4837', labelZh: '长沙联通备 58.20.127.170', labelEn: 'Changsha CU #2 58.20.127.170' },
      ],
      cm: [
        { ip: '211.142.211.124', asn: 'AS56047', labelZh: '湖南移动 211.142.211.124', labelEn: 'Hunan CM 211.142.211.124' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'chengdu',
    region: 'southwest',
    v4: { ct: '61.139.2.69', cu: '119.6.6.6', cm: '223.87.255.1' },
    v6: { ct: '', cu: '2408:8662::1', cm: '2409:8c62:e10:10::1' },
    backupsV4: {
      ct: [
        { ip: '61.139.2.69', asn: 'AS4134', labelZh: '成都电信 61.139.2.69', labelEn: 'Chengdu CT 61.139.2.69' },
        { ip: '118.123.1.1', asn: 'AS4134', labelZh: '成都电信备 118.123.1.1', labelEn: 'Chengdu CT #2 118.123.1.1' },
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
  {
    id: 'chongqing',
    region: 'southwest',
    v4: { ct: '', cu: '221.5.203.98', cm: '211.139.29.150' },
    v6: { ct: '', cu: '2408:8663::2', cm: '' },
    backupsV4: {
      ct: [],
      cu: [
        { ip: '221.5.203.98', asn: 'AS4837', labelZh: '重庆联通 221.5.203.98', labelEn: 'Chongqing CU 221.5.203.98' },
        { ip: '221.7.92.98', asn: 'AS4837', labelZh: '重庆联通备 221.7.92.98', labelEn: 'Chongqing CU #2 221.7.92.98' },
      ],
      cm: [
        { ip: '211.139.29.150', asn: 'AS9808', labelZh: '重庆移动 211.139.29.150', labelEn: 'Chongqing CM 211.139.29.150' },
      ],
    },
    backupsV6: {
      ct: [],
      cu: [
        { ip: '2408:8663::2', asn: 'AS4837', labelZh: '重庆联通 v6 2408:8663::2', labelEn: 'Chongqing CU v6 2408:8663::2' },
      ],
      cm: [],
    },
  },
  {
    id: 'xian',
    region: 'northwest',
    v4: { ct: '', cu: '113.200.1.1', cm: '211.137.130.3' },
    v6: { ct: '', cu: '', cm: '' },
    backupsV4: {
      ct: [],
      cu: [{ ip: '113.200.1.1', asn: 'AS4837', labelZh: '西安联通 113.200.1.1', labelEn: 'Xian CU 113.200.1.1' }],
      cm: [{ ip: '211.137.130.3', asn: 'AS9808', labelZh: '陕西移动 211.137.130.3', labelEn: 'Shaanxi CM 211.137.130.3' }],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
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
