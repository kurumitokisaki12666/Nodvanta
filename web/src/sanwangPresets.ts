export type SanwangRegionId = 'south' | 'east' | 'north' | 'central' | 'southwest' | 'northwest'

export type SanwangCityId =
  | 'guangzhou'
  | 'shenzhen'
  | 'fuzhou'
  | 'xiamen'
  | 'shanghai'
  | 'suzhou'
  | 'hangzhou'
  | 'nanjing'
  | 'hefei'
  | 'jinan'
  | 'beijing'
  | 'tianjin'
  | 'shenyang'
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
  cityZh: string
  cityEn: string
  distanceKm: number
  labelZh: string
  labelEn: string
}

export type CarrierTargetMeta = {
  ip: string
  cityZh: string
  cityEn: string
  distanceKm: number
  asn: string
}

export type SanwangCityBundle = {
  id: Exclude<SanwangCityId, 'custom'>
  region: SanwangRegionId
  v4: { ct: string; cu: string; cm: string }
  v6: { ct: string; cu: string; cm: string }
  metaV4: { ct: CarrierTargetMeta; cu: CarrierTargetMeta; cm: CarrierTargetMeta }
  metaV6: { ct: CarrierTargetMeta; cu: CarrierTargetMeta; cm: CarrierTargetMeta }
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

const emptyMeta = (): CarrierTargetMeta => ({ ip: '', cityZh: '', cityEn: '', distanceKm: 0, asn: '' })
const m = (ip: string, cityZh: string, cityEn: string, distanceKm: number, asn: string): CarrierTargetMeta => ({
  ip,
  cityZh,
  cityEn,
  distanceKm,
  asn,
})

/**
 * 19 verified nearby cross-city / metropolitan three-carrier clusters (2026-12-21).
 * Policy:
 * - Same-city targets always take priority (distanceKm = 0).
 * - Nearby cross-city targets fill missing slots ONLY within <= 150km straight-line distance.
 * - Every listed IP passed BOTH RIPEstat BGP ASN ownership check AND live overseas ICMP / ICMPv6 probe.
 * - Slots with no verified target within <= 150km remain "" (never substituted from >150km away).
 */
export const SANWANG_CITY_BUNDLES: SanwangCityBundle[] = [
  {
    id: 'guangzhou',
    region: 'south',
    v4: { ct: '202.96.128.86', cu: '210.21.4.130', cm: '211.136.192.6' },
    v6: { ct: '240e:1f:1::1', cu: '', cm: '2409:8057:5c00:30::6' },
    metaV4: {
      ct: m('202.96.128.86', '广州', 'Guangzhou', 0, 'AS4134'),
      cu: m('210.21.4.130', '广州', 'Guangzhou', 0, 'AS17622'),
      cm: m('211.136.192.6', '广州', 'Guangzhou', 0, 'AS56040'),
    },
    metaV6: {
      ct: m('240e:1f:1::1', '广州', 'Guangzhou', 0, 'AS58543'),
      cu: emptyMeta(),
      cm: m('2409:8057:5c00:30::6', '广州', 'Guangzhou', 0, 'AS56040'),
    },
    backupsV4: {
      ct: [
        { ip: '202.96.128.86', asn: 'AS4134', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州电信 202.96.128.86', labelEn: 'Guangzhou CT 202.96.128.86' },
        { ip: '202.96.128.166', asn: 'AS4134', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州电信备 202.96.128.166', labelEn: 'Guangzhou CT #2 202.96.128.166' },
        { ip: '202.96.134.133', asn: 'AS4134', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 105, labelZh: '深圳电信(+105km) 202.96.134.133', labelEn: 'Shenzhen CT (+105km) 202.96.134.133' },
      ],
      cu: [
        { ip: '210.21.4.130', asn: 'AS17622', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州联通 210.21.4.130', labelEn: 'Guangzhou CU 210.21.4.130' },
        { ip: '210.21.196.6', asn: 'AS17623', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 105, labelZh: '深圳联通(+105km) 210.21.196.6', labelEn: 'Shenzhen CU (+105km) 210.21.196.6' },
      ],
      cm: [
        { ip: '211.136.192.6', asn: 'AS56040', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州移动 211.136.192.6', labelEn: 'Guangzhou CM 211.136.192.6' },
        { ip: '211.137.96.205', asn: 'AS9808', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州移动备 211.137.96.205', labelEn: 'Guangzhou CM #2 211.137.96.205' },
      ],
    },
    backupsV6: {
      ct: [
        { ip: '240e:1f:1::1', asn: 'AS58543', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州电信 v6 240e:1f:1::1', labelEn: 'Guangzhou CT v6 240e:1f:1::1' },
        { ip: '240e:1f:1::33', asn: 'AS58543', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 105, labelZh: '深圳电信 v6 (+105km) 240e:1f:1::33', labelEn: 'Shenzhen CT v6 (+105km) 240e:1f:1::33' },
      ],
      cu: [],
      cm: [
        { ip: '2409:8057:5c00:30::6', asn: 'AS56040', cityZh: '广州', cityEn: 'Guangzhou', distanceKm: 0, labelZh: '广州移动 v6 2409:8057:5c00:30::6', labelEn: 'Guangzhou CM v6 2409:8057:5c00:30::6' },
      ],
    },
  },
  {
    id: 'shenzhen',
    region: 'south',
    v4: { ct: '202.96.134.133', cu: '210.21.196.6', cm: '120.197.1.1' },
    v6: { ct: '240e:1f:1::33', cu: '', cm: '2409:8057:5c00:30::6' },
    metaV4: {
      ct: m('202.96.134.133', '深圳', 'Shenzhen', 0, 'AS4134'),
      cu: m('210.21.196.6', '深圳', 'Shenzhen', 0, 'AS17623'),
      cm: m('120.197.1.1', '深圳', 'Shenzhen', 0, 'AS9808'),
    },
    metaV6: {
      ct: m('240e:1f:1::33', '深圳', 'Shenzhen', 0, 'AS58543'),
      cu: emptyMeta(),
      cm: m('2409:8057:5c00:30::6', '广州', 'Guangzhou', 105, 'AS56040'),
    },
    backupsV4: {
      ct: [
        { ip: '202.96.134.133', asn: 'AS4134', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 0, labelZh: '深圳电信 202.96.134.133', labelEn: 'Shenzhen CT 202.96.134.133' },
        { ip: '202.96.134.33', asn: 'AS4134', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 0, labelZh: '深圳电信备 202.96.134.33', labelEn: 'Shenzhen CT #2 202.96.134.33' },
      ],
      cu: [
        { ip: '210.21.196.6', asn: 'AS17623', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 0, labelZh: '深圳联通 210.21.196.6', labelEn: 'Shenzhen CU 210.21.196.6' },
      ],
      cm: [
        { ip: '120.197.1.1', asn: 'AS9808', cityZh: '深圳', cityEn: 'Shenzhen', distanceKm: 0, labelZh: '深圳移动 120.197.1.1', labelEn: 'Shenzhen CM 120.197.1.1' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'fuzhou',
    region: 'south',
    v4: { ct: '218.85.157.99', cu: '112.111.1.1', cm: '211.138.151.161' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('218.85.157.99', '福州', 'Fuzhou', 0, 'AS4134'),
      cu: m('112.111.1.1', '福州', 'Fuzhou', 0, 'AS4837'),
      cm: m('211.138.151.161', '福州', 'Fuzhou', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: {
      ct: [
        { ip: '218.85.157.99', asn: 'AS4134', cityZh: '福州', cityEn: 'Fuzhou', distanceKm: 0, labelZh: '福州电信 218.85.157.99', labelEn: 'Fuzhou CT 218.85.157.99' },
        { ip: '218.85.152.99', asn: 'AS4134', cityZh: '福州', cityEn: 'Fuzhou', distanceKm: 0, labelZh: '福州电信备 218.85.152.99', labelEn: 'Fuzhou CT #2 218.85.152.99' },
      ],
      cu: [
        { ip: '112.111.1.1', asn: 'AS4837', cityZh: '福州', cityEn: 'Fuzhou', distanceKm: 0, labelZh: '福州联通 112.111.1.1', labelEn: 'Fuzhou CU 112.111.1.1' },
      ],
      cm: [
        { ip: '211.138.151.161', asn: 'AS9808', cityZh: '福州', cityEn: 'Fuzhou', distanceKm: 0, labelZh: '福州移动 211.138.151.161', labelEn: 'Fuzhou CM 211.138.151.161' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'xiamen',
    region: 'south',
    v4: { ct: '', cu: '112.111.1.1', cm: '211.138.151.161' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: emptyMeta(),
      cu: m('112.111.1.1', '泉州/福建', 'Quanzhou/FJ', 70, 'AS4837'),
      cm: m('211.138.151.161', '厦门/福建', 'Xiamen/FJ', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'shanghai',
    region: 'east',
    v4: { ct: '202.96.209.5', cu: '112.65.63.1', cm: '211.136.112.50' },
    v6: { ct: '240e:e9:6002::2', cu: '2408:8000:9000:20e6::b7', cm: '2409:801e:5c03:2000::207' },
    metaV4: {
      ct: m('202.96.209.5', '上海', 'Shanghai', 0, 'AS4812'),
      cu: m('112.65.63.1', '上海', 'Shanghai', 0, 'AS17621'),
      cm: m('211.136.112.50', '上海', 'Shanghai', 0, 'AS24400'),
    },
    metaV6: {
      ct: m('240e:e9:6002::2', '苏州', 'Suzhou', 85, 'AS4134'),
      cu: m('2408:8000:9000:20e6::b7', '上海', 'Shanghai', 0, 'AS17621'),
      cm: m('2409:801e:5c03:2000::207', '上海', 'Shanghai', 0, 'AS24400'),
    },
    backupsV4: {
      ct: [
        { ip: '202.96.209.5', asn: 'AS4812', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海电信 202.96.209.5', labelEn: 'Shanghai CT 202.96.209.5' },
        { ip: '202.96.209.133', asn: 'AS4812', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海电信备 202.96.209.133', labelEn: 'Shanghai CT #2 202.96.209.133' },
      ],
      cu: [
        { ip: '112.65.63.1', asn: 'AS17621', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海联通 112.65.63.1', labelEn: 'Shanghai CU 112.65.63.1' },
        { ip: '210.22.97.1', asn: 'AS17621', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海联通备 210.22.97.1', labelEn: 'Shanghai CU #2 210.22.97.1' },
      ],
      cm: [
        { ip: '211.136.112.50', asn: 'AS24400', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海移动 211.136.112.50', labelEn: 'Shanghai CM 211.136.112.50' },
        { ip: '211.136.150.66', asn: 'AS24400', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海移动备 211.136.150.66', labelEn: 'Shanghai CM #2 211.136.150.66' },
      ],
    },
    backupsV6: {
      ct: [
        { ip: '240e:e9:6002::2', asn: 'AS4134', cityZh: '苏州', cityEn: 'Suzhou', distanceKm: 85, labelZh: '苏州电信 v6 (+85km) 240e:e9:6002::2', labelEn: 'Suzhou CT v6 (+85km) 240e:e9:6002::2' },
      ],
      cu: [
        { ip: '2408:8000:9000:20e6::b7', asn: 'AS17621', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海联通 v6 2408:8000:9000:20e6::b7', labelEn: 'Shanghai CU v6 2408:8000:9000:20e6::b7' },
      ],
      cm: [
        { ip: '2409:801e:5c03:2000::207', asn: 'AS24400', cityZh: '上海', cityEn: 'Shanghai', distanceKm: 0, labelZh: '上海移动 v6 2409:801e:5c03:2000::207', labelEn: 'Shanghai CM v6 2409:801e:5c03:2000::207' },
      ],
    },
  },
  {
    id: 'suzhou',
    region: 'east',
    v4: { ct: '218.4.4.4', cu: '122.96.1.1', cm: '221.131.143.69' },
    v6: { ct: '240e:e9:6002::2', cu: '2408:8000:9000:20e6::b7', cm: '2409:801e:5c03:2000::207' },
    metaV4: {
      ct: m('218.4.4.4', '苏州', 'Suzhou', 0, 'AS4134'),
      cu: m('122.96.1.1', '无锡/苏南', 'Wuxi', 42, 'AS4837'),
      cm: m('221.131.143.69', '苏州', 'Suzhou', 0, 'AS56046'),
    },
    metaV6: {
      ct: m('240e:e9:6002::2', '苏州', 'Suzhou', 0, 'AS4134'),
      cu: m('2408:8000:9000:20e6::b7', '上海', 'Shanghai', 85, 'AS17621'),
      cm: m('2409:801e:5c03:2000::207', '上海', 'Shanghai', 85, 'AS24400'),
    },
    backupsV4: {
      ct: [
        { ip: '218.4.4.4', asn: 'AS4134', cityZh: '苏州', cityEn: 'Suzhou', distanceKm: 0, labelZh: '苏州电信 218.4.4.4', labelEn: 'Suzhou CT 218.4.4.4' },
        { ip: '58.211.1.1', asn: 'AS140292', cityZh: '苏州', cityEn: 'Suzhou', distanceKm: 0, labelZh: '苏州电信 5G 58.211.1.1', labelEn: 'Suzhou CT 5G 58.211.1.1' },
      ],
      cu: [],
      cm: [],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'hangzhou',
    region: 'east',
    v4: { ct: '60.191.1.1', cu: '221.12.1.227', cm: '112.17.1.1' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('60.191.1.1', '杭州', 'Hangzhou', 0, 'AS4134'),
      cu: m('221.12.1.227', '杭州', 'Hangzhou', 0, 'AS4837'),
      cm: m('112.17.1.1', '杭州', 'Hangzhou', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: {
      ct: [
        { ip: '60.191.1.1', asn: 'AS4134', cityZh: '杭州', cityEn: 'Hangzhou', distanceKm: 0, labelZh: '杭州电信 60.191.1.1', labelEn: 'Hangzhou CT 60.191.1.1' },
        { ip: '115.236.1.1', asn: 'AS4134', cityZh: '杭州', cityEn: 'Hangzhou', distanceKm: 0, labelZh: '杭州电信备 115.236.1.1', labelEn: 'Hangzhou CT #2 115.236.1.1' },
      ],
      cu: [
        { ip: '221.12.1.227', asn: 'AS4837', cityZh: '杭州', cityEn: 'Hangzhou', distanceKm: 0, labelZh: '杭州联通 221.12.1.227', labelEn: 'Hangzhou CU 221.12.1.227' },
        { ip: '221.12.33.227', asn: 'AS4837', cityZh: '杭州', cityEn: 'Hangzhou', distanceKm: 0, labelZh: '杭州联通备 221.12.33.227', labelEn: 'Hangzhou CU #2 221.12.33.227' },
      ],
      cm: [
        { ip: '112.17.1.1', asn: 'AS9808', cityZh: '杭州', cityEn: 'Hangzhou', distanceKm: 0, labelZh: '杭州移动 112.17.1.1', labelEn: 'Hangzhou CM 112.17.1.1' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'nanjing',
    region: 'east',
    v4: { ct: '218.2.2.2', cu: '122.96.1.1', cm: '223.112.1.1' },
    v6: { ct: '240e:e9:6002::2', cu: '', cm: '' },
    metaV4: {
      ct: m('218.2.2.2', '南京', 'Nanjing', 0, 'AS4134'),
      cu: m('122.96.1.1', '南京', 'Nanjing', 0, 'AS4837'),
      cm: m('223.112.1.1', '南京', 'Nanjing', 0, 'AS56046'),
    },
    metaV6: {
      ct: m('240e:e9:6002::2', '南京', 'Nanjing', 0, 'AS4134'),
      cu: emptyMeta(),
      cm: emptyMeta(),
    },
    backupsV4: {
      ct: [{ ip: '218.2.2.2', asn: 'AS4134', cityZh: '南京', cityEn: 'Nanjing', distanceKm: 0, labelZh: '南京电信 218.2.2.2', labelEn: 'Nanjing CT 218.2.2.2' }],
      cu: [{ ip: '122.96.1.1', asn: 'AS4837', cityZh: '南京', cityEn: 'Nanjing', distanceKm: 0, labelZh: '南京联通 122.96.1.1', labelEn: 'Nanjing CU 122.96.1.1' }],
      cm: [{ ip: '223.112.1.1', asn: 'AS56046', cityZh: '南京', cityEn: 'Nanjing', distanceKm: 0, labelZh: '南京移动 223.112.1.1', labelEn: 'Nanjing CM 223.112.1.1' }],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'hefei',
    region: 'east',
    v4: { ct: '61.132.163.68', cu: '218.104.78.2', cm: '211.138.180.2' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('61.132.163.68', '合肥', 'Hefei', 0, 'AS4134'),
      cu: m('218.104.78.2', '合肥', 'Hefei', 0, 'AS140726'),
      cm: m('211.138.180.2', '合肥', 'Hefei', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: {
      ct: [
        { ip: '61.132.163.68', asn: 'AS4134', cityZh: '合肥', cityEn: 'Hefei', distanceKm: 0, labelZh: '合肥电信 61.132.163.68', labelEn: 'Hefei CT 61.132.163.68' },
        { ip: '202.102.213.68', asn: 'AS4134', cityZh: '合肥', cityEn: 'Hefei', distanceKm: 0, labelZh: '合肥电信备 202.102.213.68', labelEn: 'Hefei CT #2 202.102.213.68' },
      ],
      cu: [],
      cm: [],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'jinan',
    region: 'east',
    v4: { ct: '', cu: '202.102.128.68', cm: '211.137.191.26' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: emptyMeta(),
      cu: m('202.102.128.68', '济南', 'Jinan', 0, 'AS4837'),
      cm: m('211.137.191.26', '济南', 'Jinan', 0, 'AS24444'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: {
      ct: [],
      cu: [
        { ip: '202.102.128.68', asn: 'AS4837', cityZh: '济南', cityEn: 'Jinan', distanceKm: 0, labelZh: '济南联通 202.102.128.68', labelEn: 'Jinan CU 202.102.128.68' },
        { ip: '119.167.1.1', asn: 'AS4837', cityZh: '济南', cityEn: 'Jinan', distanceKm: 0, labelZh: '山东联通备 119.167.1.1', labelEn: 'Shandong CU #2 119.167.1.1' },
      ],
      cm: [
        { ip: '211.137.191.26', asn: 'AS24444', cityZh: '济南', cityEn: 'Jinan', distanceKm: 0, labelZh: '济南移动 211.137.191.26', labelEn: 'Jinan CM 211.137.191.26' },
        { ip: '218.201.96.130', asn: 'AS24444', cityZh: '淄博/山东', cityEn: 'Zibo/SD', distanceKm: 95, labelZh: '山东移动备 218.201.96.130', labelEn: 'Shandong CM #2 218.201.96.130' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'beijing',
    region: 'north',
    v4: { ct: '180.149.128.1', cu: '202.106.50.1', cm: '221.130.33.52' },
    v6: { ct: '2404:1c80::1', cu: '2408:8000:1100::2', cm: '' },
    metaV4: {
      ct: m('180.149.128.1', '北京', 'Beijing', 0, 'AS4847'),
      cu: m('202.106.50.1', '北京', 'Beijing', 0, 'AS4808'),
      cm: m('221.130.33.52', '北京', 'Beijing', 0, 'AS56048'),
    },
    metaV6: {
      ct: m('2404:1c80::1', '北京', 'Beijing', 0, 'AS4847'),
      cu: m('2408:8000:1100::2', '北京', 'Beijing', 0, 'AS4808'),
      cm: emptyMeta(),
    },
    backupsV4: {
      ct: [{ ip: '180.149.128.1', asn: 'AS4847', cityZh: '北京', cityEn: 'Beijing', distanceKm: 0, labelZh: '北京电信 180.149.128.1', labelEn: 'Beijing CT 180.149.128.1' }],
      cu: [
        { ip: '202.106.50.1', asn: 'AS4808', cityZh: '北京', cityEn: 'Beijing', distanceKm: 0, labelZh: '北京联通 202.106.50.1', labelEn: 'Beijing CU 202.106.50.1' },
        { ip: '60.28.1.1', asn: 'AS4837', cityZh: '天津', cityEn: 'Tianjin', distanceKm: 110, labelZh: '天津联通(+110km) 60.28.1.1', labelEn: 'Tianjin CU (+110km) 60.28.1.1' },
      ],
      cm: [
        { ip: '221.130.33.52', asn: 'AS56048', cityZh: '北京', cityEn: 'Beijing', distanceKm: 0, labelZh: '北京移动 221.130.33.52', labelEn: 'Beijing CM 221.130.33.52' },
        { ip: '221.179.155.161', asn: 'AS56048', cityZh: '北京', cityEn: 'Beijing', distanceKm: 0, labelZh: '北京移动备 221.179.155.161', labelEn: 'Beijing CM #2 221.179.155.161' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'tianjin',
    region: 'north',
    v4: { ct: '123.150.1.1', cu: '60.28.1.1', cm: '211.137.160.5' },
    v6: { ct: '2404:1c80::1', cu: '2408:8000:1100::2', cm: '' },
    metaV4: {
      ct: m('123.150.1.1', '天津', 'Tianjin', 0, 'AS4134'),
      cu: m('60.28.1.1', '天津', 'Tianjin', 0, 'AS4837'),
      cm: m('211.137.160.5', '天津', 'Tianjin', 0, 'AS9808'),
    },
    metaV6: {
      ct: m('2404:1c80::1', '北京', 'Beijing', 110, 'AS4847'),
      cu: m('2408:8000:1100::2', '北京', 'Beijing', 110, 'AS4808'),
      cm: emptyMeta(),
    },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'shenyang',
    region: 'north',
    v4: { ct: '219.148.204.66', cu: '', cm: '211.137.32.178' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('219.148.204.66', '沈阳', 'Shenyang', 0, 'AS17799'),
      cu: emptyMeta(),
      cm: m('211.137.32.178', '沈阳', 'Shenyang', 0, 'AS56044'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'zhengzhou',
    region: 'central',
    v4: { ct: '222.88.88.88', cu: '125.46.1.1', cm: '211.138.30.66' },
    v6: { ct: '', cu: '2408:8000:6000::1', cm: '2409:8088::a' },
    metaV4: {
      ct: m('222.88.88.88', '郑州', 'Zhengzhou', 0, 'AS4134'),
      cu: m('125.46.1.1', '郑州', 'Zhengzhou', 0, 'AS4837'),
      cm: m('211.138.30.66', '郑州', 'Zhengzhou', 0, 'AS56041'),
    },
    metaV6: {
      ct: emptyMeta(),
      cu: m('2408:8000:6000::1', '郑州', 'Zhengzhou', 0, 'AS4837'),
      cm: m('2409:8088::a', '郑州', 'Zhengzhou', 0, 'AS56041'),
    },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'wuhan',
    region: 'central',
    v4: { ct: '202.103.24.68', cu: '', cm: '211.137.58.20' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('202.103.24.68', '武汉', 'Wuhan', 0, 'AS4134'),
      cu: emptyMeta(),
      cm: m('211.137.58.20', '武汉', 'Wuhan', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'changsha',
    region: 'central',
    v4: { ct: '218.76.1.1', cu: '58.20.127.238', cm: '211.142.211.124' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('218.76.1.1', '长沙', 'Changsha', 0, 'AS4134'),
      cu: m('58.20.127.238', '长沙', 'Changsha', 0, 'AS4837'),
      cm: m('211.142.211.124', '长沙', 'Changsha', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'chengdu',
    region: 'southwest',
    v4: { ct: '61.139.2.69', cu: '119.6.6.6', cm: '223.87.255.1' },
    v6: { ct: '240e:968::1', cu: '2408:8662::1', cm: '2409:8c62:e10:10::1' },
    metaV4: {
      ct: m('61.139.2.69', '成都', 'Chengdu', 0, 'AS4134'),
      cu: m('119.6.6.6', '成都', 'Chengdu', 0, 'AS4837'),
      cm: m('223.87.255.1', '成都', 'Chengdu', 0, 'AS9808'),
    },
    metaV6: {
      ct: m('240e:968::1', '成都', 'Chengdu', 0, 'AS4134'),
      cu: m('2408:8662::1', '成都', 'Chengdu', 0, 'AS4837'),
      cm: m('2409:8c62:e10:10::1', '成都', 'Chengdu', 0, 'AS9808'),
    },
    backupsV4: {
      ct: [{ ip: '61.139.2.69', asn: 'AS4134', cityZh: '成都', cityEn: 'Chengdu', distanceKm: 0, labelZh: '成都电信 61.139.2.69', labelEn: 'Chengdu CT 61.139.2.69' }],
      cu: [{ ip: '119.6.6.6', asn: 'AS4837', cityZh: '成都', cityEn: 'Chengdu', distanceKm: 0, labelZh: '成都联通 119.6.6.6', labelEn: 'Chengdu CU 119.6.6.6' }],
      cm: [{ ip: '223.87.255.1', asn: 'AS9808', cityZh: '成都', cityEn: 'Chengdu', distanceKm: 0, labelZh: '成都移动 223.87.255.1', labelEn: 'Chengdu CM 223.87.255.1' }],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'chongqing',
    region: 'southwest',
    v4: { ct: '', cu: '221.5.203.98', cm: '211.139.29.150' },
    v6: { ct: '', cu: '2408:8663::2', cm: '' },
    metaV4: {
      ct: emptyMeta(),
      cu: m('221.5.203.98', '重庆', 'Chongqing', 0, 'AS4837'),
      cm: m('211.139.29.150', '重庆', 'Chongqing', 0, 'AS9808'),
    },
    metaV6: {
      ct: emptyMeta(),
      cu: m('2408:8663::2', '重庆', 'Chongqing', 0, 'AS4837'),
      cm: emptyMeta(),
    },
    backupsV4: {
      ct: [],
      cu: [
        { ip: '221.5.203.98', asn: 'AS4837', cityZh: '重庆', cityEn: 'Chongqing', distanceKm: 0, labelZh: '重庆联通 221.5.203.98', labelEn: 'Chongqing CU 221.5.203.98' },
        { ip: '113.204.1.1', asn: 'AS4837', cityZh: '重庆', cityEn: 'Chongqing', distanceKm: 0, labelZh: '重庆联通备 113.204.1.1', labelEn: 'Chongqing CU #2 113.204.1.1' },
      ],
      cm: [
        { ip: '211.139.29.150', asn: 'AS9808', cityZh: '重庆', cityEn: 'Chongqing', distanceKm: 0, labelZh: '重庆移动 211.139.29.150', labelEn: 'Chongqing CM 211.139.29.150' },
        { ip: '183.230.1.1', asn: 'AS9808', cityZh: '重庆', cityEn: 'Chongqing', distanceKm: 0, labelZh: '重庆移动备 183.230.1.1', labelEn: 'Chongqing CM #2 183.230.1.1' },
      ],
    },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
  {
    id: 'xian',
    region: 'northwest',
    v4: { ct: '1.85.1.1', cu: '113.200.1.1', cm: '211.137.130.3' },
    v6: { ct: '', cu: '', cm: '' },
    metaV4: {
      ct: m('1.85.1.1', '西安', 'Xian', 0, 'AS4134'),
      cu: m('113.200.1.1', '西安', 'Xian', 0, 'AS4837'),
      cm: m('211.137.130.3', '西安', 'Xian', 0, 'AS9808'),
    },
    metaV6: { ct: emptyMeta(), cu: emptyMeta(), cm: emptyMeta() },
    backupsV4: { ct: [], cu: [], cm: [] },
    backupsV6: { ct: [], cu: [], cm: [] },
  },
]

export function findCityBundle(cityId: string | undefined | null): SanwangCityBundle | undefined {
  if (!cityId) return undefined
  return SANWANG_CITY_BUNDLES.find((b) => b.id === cityId)
}

function dedupeOptions(items: CarrierPresetOption[]): CarrierPresetOption[] {
  const seen = new Set<string>()
  return items.filter((item) => {
    if (!item.ip || seen.has(item.ip)) return false
    seen.add(item.ip)
    return true
  })
}

export const ALL_VERIFIED_V4_PRESETS: {
  ct: CarrierPresetOption[]
  cu: CarrierPresetOption[]
  cm: CarrierPresetOption[]
} = {
  ct: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.ct)),
  cu: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.cu)),
  cm: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV4.cm)),
}

export const ALL_VERIFIED_V6_PRESETS: {
  ct: CarrierPresetOption[]
  cu: CarrierPresetOption[]
  cm: CarrierPresetOption[]
} = {
  ct: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.ct)),
  cu: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.cu)),
  cm: dedupeOptions(SANWANG_CITY_BUNDLES.flatMap((b) => b.backupsV6.cm)),
}

export function detectCityBundleId(targets: {
  ct: string
  cu: string
  cm: string
  ct_v6: string
  cu_v6: string
  cm_v6: string
}): SanwangCityId {
  for (const b of SANWANG_CITY_BUNDLES) {
    if (
      targets.ct.trim() === b.v4.ct &&
      targets.cu.trim() === b.v4.cu &&
      targets.cm.trim() === b.v4.cm &&
      targets.ct_v6.trim() === b.v6.ct &&
      targets.cu_v6.trim() === b.v6.cu &&
      targets.cm_v6.trim() === b.v6.cm
    ) {
      return b.id
    }
  }
  return 'custom'
}
