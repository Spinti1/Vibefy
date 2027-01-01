#version 330 core
// Music light pass from the supplied Overglow 1.0.0, translated from WGSL with Naga 30.
struct Music {
    vec3 a;
    vec3 b;
    float time;
    float bass;
    float mid;
    float high;
    float beat;
};
const uint LAMPS = 0u;
const uint AURORA = 1u;
const uint RAYS = 2u;
const uint STARS = 3u;
const uint DROPS = 4u;
const uint RECORD = 5u;
const uint WAVES = 6u;
const uint STRINGS = 7u;
const uint SILK = 8u;
const uint RIPPLES = 9u;
const uint SCOPE = 10u;
const uint RIDGES = 11u;
const uint NEON = 12u;
const uint OCEAN = 13u;
const uint LAVA = 14u;
const uint TUNNEL = 15u;
const uint RAIN = 16u;
const uint FIREFLIES = 17u;
const uint FIRE = 18u;
const uint HONEYCOMB = 19u;
const uint KALEIDOSCOPE = 20u;
const uint SMOKE = 21u;
const uint GALAXY = 22u;
const uint BLACK_HOLE = 23u;
const uint EDGES = 24u;
const uint RING = 25u;
const uint FOIL = 26u;
const uint FLARE = 27u;
const uint BEAMS = 28u;
const uint ROAD = 29u;
const uint PANE = 30u;
const uint SKY = 31u;
const uint PEAKS = 32u;
const uint SNOW = 33u;
const uint DEEP = 34u;
const uint EARTH = 35u;
const uint ABYSS = 36u;
const uint NEBULA = 37u;
const uint RINGS = 38u;
const uint LAKE = 39u;
const uint AURORA_LAKE = 40u;
const float ROAD_SKY = 0.56;
const float SHORE = 0.7;

float px = 0.0;

smooth in vec2 _vs2fs_location0;
uniform vec2 _vs2fs_location1;
uniform vec4 _vs2fs_location2;
uniform vec4 _vs2fs_location3;
uniform vec4 _vs2fs_location4;
uniform vec2 _vs2fs_location5;
layout(location = 0) out vec4 _fs2p_location0;

float hash(vec2 p) {
    uint h = 0u;
    uvec2 i_33 = uvec2(ivec2(p));
    h = ((i_33.x * 2654435761u) ^ (i_33.y * 2246822519u));
    uint _e11 = h;
    uint _e12 = h;
    h = ((_e11 ^ (_e12 >> 15u)) * 739982445u);
    uint _e18 = h;
    uint _e19 = h;
    h = ((_e18 ^ (_e19 >> 12u)) * 695872825u);
    uint _e25 = h;
    uint _e26 = h;
    return (float(((_e25 ^ (_e26 >> 15u)) >> 8u)) / 16777216.0);
}

float sq(float x) {
    return (x * x);
}

float noise(vec2 p_1) {
    uvec4 h_1 = uvec4(0u);
    vec2 i_34 = floor(p_1);
    vec2 f = (p_1 - i_34);
    vec2 u = ((f * f) * (vec2(3.0) - (2.0 * f)));
    uvec2 at_2 = (uvec2(ivec2(i_34)) * uvec2(2654435761u, 2246822519u));
    uvec2 to_1 = (at_2 + uvec2(2654435761u, 2246822519u));
    h_1 = (uvec4(at_2.x, to_1.x, at_2.x, to_1.x) ^ uvec4(at_2.y, at_2.y, to_1.y, to_1.y));
    uvec4 _e32 = h_1;
    uvec4 _e33 = h_1;
    h_1 = ((_e32 ^ (_e33 >> uvec4(15u))) * 739982445u);
    uvec4 _e40 = h_1;
    uvec4 _e41 = h_1;
    h_1 = ((_e40 ^ (_e41 >> uvec4(12u))) * 695872825u);
    uvec4 _e48 = h_1;
    uvec4 _e49 = h_1;
    vec4 n_1 = (vec4(((_e48 ^ (_e49 >> uvec4(15u))) >> uvec4(8u))) / vec4(16777216.0));
    vec2 e = mix(n_1.xz, n_1.yw, u.x);
    return mix(e.x, e.y, u.y);
}

float mist(vec2 p_2) {
    float _e1 = noise(p_2);
    float _e12 = noise((mat2x2(vec2(1.7, 1.3), vec2(-1.3, 1.7)) * p_2));
    return ((_e1 * 0.62) + (_e12 * 0.38));
}

vec3 lamps(vec2 q, Music m) {
    float t_3 = (m.time * 0.35);
    vec2 c_2 = (q - vec2((cos(t_3) * 0.55), (sin((t_3 * 0.8)) * 0.3)));
    vec2 d_1 = (q + vec2((cos(((t_3 * 0.7) + 1.0)) * 0.6), (sin((t_3 * 0.9)) * 0.34)));
    return ((((m.a * exp((-(dot(c_2, c_2)) * 2.6))) * (0.36 + (0.26 * m.bass))) + ((m.b * exp((-(dot(d_1, d_1)) * 3.2))) * (0.34 + (0.24 * m.mid)))) + (((m.a * exp((-(dot(q, q)) * 5.0))) * 0.22) * m.beat));
}

vec3 aurora(vec2 uv_1, vec2 q_1, Music m_1) {
    vec3 col = vec3(0.0);
    int i = 0;
    float t_4 = m_1.time;
    bool loop_init = true;
    while(true) {
        if (!loop_init) {
            int _e194 = i;
            i = (_e194 + 1);
        }
        loop_init = false;
        int _e9 = i;
        if ((_e9 < 3)) {
        } else {
            break;
        }
        {
            int _e12 = i;
            float n_2 = float(_e12);
            float x_25 = ((q_1.x * (1.0 + (0.22 * n_2))) + (n_2 * 3.7));
            float bend_1 = (((sin((((x_25 * 1.7) + (t_4 * 0.32)) + n_2)) * 0.1) + (sin(((x_25 * 3.1) - (t_4 * 0.21))) * 0.045)) + (sin(((((x_25 * 0.8) - (t_4 * 0.17)) + (n_2 * 2.0)) + sin(((x_25 * 2.3) + (t_4 * 0.13))))) * 0.11));
            float y_1 = (uv_1.y - ((0.44 + (0.18 * n_2)) + bend_1));
            float _e81 = noise(vec2((((x_25 * 6.0) + (bend_1 * 11.0)) + (t_4 * 0.2)), ((t_4 * 0.17) + (n_2 * 5.0))));
            float fold = smoothstep(0.12, 0.95, _e81);
            float fine = (0.5 + (0.25 * (sin((((x_25 * 41.0) + (bend_1 * 47.0)) + (fold * 5.0))) + sin((((x_25 * 67.0) - (bend_1 * 31.0)) + (t_4 * 0.6))))));
            float tall_2 = ((3.6 - (1.6 * m_1.bass)) - (n_2 * 0.3));
            float veil = ((((y_1 > 0.0) ? exp((-(y_1) * 20.0)) : exp((y_1 * tall_2))) * (0.14 + (1.1 * fold))) * (0.72 + (0.5 * fine)));
            float hem = (exp((-(abs((y_1 + 0.01))) * 38.0)) * fold);
            vec3 tint_2 = mix(m_1.a, m_1.b, clamp((((n_2 * 0.35) + (0.35 * sin(((x_25 * 0.9) + (t_4 * 0.15))))) - (y_1 * 1.3)), 0.0, 1.0));
            vec3 _e163 = col;
            col = (_e163 + ((((tint_2 * veil) * ((0.42 + (0.4 * m_1.bass)) + (0.22 * m_1.beat))) + ((mix(tint_2, vec3(1.0), 0.45) * hem) * (0.24 + (0.35 * m_1.high)))) * (1.0 - (0.22 * n_2))));
        }
    }
    vec2 at_3 = (fract((q_1 * 46.0)) - vec2(0.5));
    float _e205 = hash(floor((q_1 * 46.0)));
    float star_1 = ((step(0.94, _e205) * exp((-(dot(at_3, at_3)) * 260.0))) * (0.5 + (0.5 * sin(((t_4 * 1.6) + (_e205 * 90.0))))));
    vec3 _e225 = col;
    return (_e225 + vec3(((star_1 * 0.7) * (1.0 - uv_1.y))));
}

vec3 rays(vec2 q_2, Music m_2) {
    float r_3 = length(q_2);
    vec2 dir_1 = (q_2 / vec2(max(r_3, 0.0001)));
    float t_5 = (m_2.time * 0.22);
    float _e17 = noise(((dir_1 * 2.6) + vec2(t_5, (-(t_5) * 0.7))));
    float _e24 = noise(((dir_1 * 9.0) - vec2((t_5 * 1.3), t_5)));
    float ray = smoothstep(0.25, 0.95, ((_e17 * 0.65) + (_e24 * 0.45)));
    float far_2 = exp((-(r_3) * (1.9 - (0.6 * m_2.bass))));
    return ((mix(m_2.a, m_2.b, clamp(((_e17 * 1.2) - 0.1), 0.0, 1.0)) * far_2) * (0.16 + (ray * ((0.6 + (0.5 * m_2.bass)) + (0.45 * m_2.beat)))));
}

vec3 stars(vec2 q_3, Music m_3) {
    vec3 col_1 = vec3(0.0);
    int i_1 = 0;
    float t_6 = m_3.time;
    vec2 p_16 = ((q_3 * 1.35) + vec2((t_6 * 0.03), (-(t_6) * 0.018)));
    float _e17 = noise(((p_16 * 1.3) + vec2(4.0)));
    float bend_2 = (_e17 * 1.1);
    float _e22 = mist((p_16 + vec2(bend_2)));
    float _e33 = mist((((p_16 * 0.9) + vec2(9.0, 3.0)) - vec2((bend_2 * 0.5))));
    col_1 = ((((m_3.a * smoothstep(0.42, 0.95, _e22)) * (0.4 + (0.45 * m_3.bass))) + ((m_3.b * smoothstep(0.45, 0.95, _e33)) * (0.45 + (0.45 * m_3.mid)))) + ((mix(m_3.a, m_3.b, 0.5) * exp((-(dot(q_3, q_3)) * 7.0))) * (0.12 + (0.3 * m_3.beat))));
    vec2 dir_2 = (q_3 / vec2(max(length(q_3), 0.0001)));
    bool loop_init_1 = true;
    while(true) {
        if (!loop_init_1) {
            int _e219 = i_1;
            i_1 = (_e219 + 1);
        }
        loop_init_1 = false;
        int _e82 = i_1;
        if ((_e82 < 6)) {
        } else {
            break;
        }
        {
            int _e85 = i_1;
            float n_3 = float(_e85);
            float near_1 = fract(((t_6 * 0.045) + (n_3 / 6.0)));
            float size_2 = mix(22.0, 2.6, sqrt(near_1));
            vec2 g_1 = ((q_3 * size_2) + vec2((n_3 * 17.3)));
            vec2 cell = floor(g_1);
            float _e107 = hash((cell + vec2((n_3 * 7.0))));
            if ((_e107 > 0.45)) {
                vec2 to_2 = (vec2(0.5) - abs((fract(g_1) - vec2(0.5))));
                float _e125 = hash((cell + vec2(31.0)));
                float _e129 = hash((cell + vec2(87.0)));
                vec2 at_4 = (((fract(g_1) - vec2(0.5)) - ((vec2(_e125, _e129) - vec2(0.5)) * 0.7)) / vec2(size_2));
                float along = (dot(at_4, dir_2) / (1.0 + ((near_1 * near_1) * (3.0 + (9.0 * m_3.beat)))));
                float across = dot(at_4, vec2(-(dir_2.y), dir_2.x));
                float d_2 = (((along * along) + (across * across)) * 1000000.0);
                float r_4 = (mix(0.55, 2.1, near_1) * (0.6 + (0.8 * fract((_e107 * 13.0)))));
                float light_1 = (exp((-(d_2) / (r_4 * r_4))) + (0.1 * exp((-(sqrt(d_2)) / (r_4 * 3.2)))));
                vec3 _e184 = col_1;
                col_1 = (_e184 + (((((mix(vec3(1.0), mix(m_3.a, m_3.b, fract((_e107 * 7.0))), 0.3) * light_1) * smoothstep(0.0, 0.3, near_1)) * smoothstep(1.0, 0.86, near_1)) * (0.75 + (0.6 * m_3.high))) * smoothstep(0.0, 0.15, min(to_2.x, to_2.y))));
            }
        }
    }
    vec3 _e221 = col_1;
    return _e221;
}

vec3 drops(vec2 q_4, Music m_4) {
    float sum = 0.0;
    vec2 slope = vec2(0.0);
    int i_2 = 0;
    float t_7 = (m_4.time * 0.8);
    bool loop_init_2 = true;
    while(true) {
        if (!loop_init_2) {
            int _e82 = i_2;
            i_2 = (_e82 + 1);
        }
        loop_init_2 = false;
        int _e12 = i_2;
        if ((_e12 < 9)) {
        } else {
            break;
        }
        {
            int _e15 = i_2;
            float n_4 = float(_e15);
            vec2 c_3 = vec2((sin(((t_7 * (0.19 + (0.031 * n_4))) + (n_4 * 2.4))) * (0.5 + (0.085 * n_4))), (cos(((t_7 * (0.23 + (0.023 * n_4))) + (n_4 * 1.7))) * 0.46));
            int _e52 = i_2;
            float size_3 = (((0.1 + (0.045 * sin((n_4 * 1.9)))) + ((((_e52 % 2) == 0) ? m_4.bass : m_4.mid) * 0.055)) + (0.012 * m_4.beat));
            vec2 d_3 = (q_4 - c_3);
            float near_2 = (1.0 / (dot(d_3, d_3) + 0.0004));
            float pull = ((size_3 * size_3) * near_2);
            float _e73 = sum;
            sum = (_e73 + pull);
            vec2 _e75 = slope;
            slope = (_e75 - (((2.0 * pull) * near_2) * d_3));
        }
    }
    float _e84 = sum;
    float _e88 = sum;
    float _e92 = sum;
    vec2 _e94 = slope;
    float edge = ((1.0 - inversesqrt(_e84)) / max((((0.5 * inversesqrt(_e88)) / _e92) * length(_e94)), 4.0));
    vec2 _e100 = slope;
    vec2 _e102 = slope;
    vec2 out_1 = (-(_e100) / vec2(max(length(_e102), 0.0001)));
    float inside = smoothstep(-0.0011, 0.0011, edge);
    float rim = (1.0 - clamp((edge / 0.062), 0.0, 1.0));
    float lit = max(dot(out_1, vec2(-0.5, -0.86)), 0.0);
    float back = max(dot(out_1, vec2(0.5, 0.86)), 0.0);
    vec3 tint_3 = mix(m_4.a, m_4.b, clamp(((0.5 + (q_4.x * 0.6)) + (q_4.y * 0.6)), 0.0, 1.0));
    float _e176 = sq(((rim - 0.52) / 0.13));
    vec3 body = ((tint_3 * ((0.13 + (0.1 * m_4.beat)) + (((0.5 * rim) + (0.2 * back)) * rim))) + (mix(tint_3, vec3(1.0), 0.75) * ((pow(rim, 5.0) * ((0.12 + (lit * 1.1)) + (back * 0.5))) + ((exp(-(_e176)) * pow(lit, 9.0)) * 0.55))));
    vec3 around = ((tint_3 * exp((min(edge, 0.0) * 8.0))) * ((0.12 + (0.2 * m_4.bass)) + (0.1 * m_4.beat)));
    return mix(around, body, inside);
}

float thread(float d, float wide, float glow) {
    float a = abs(d);
    float _e9 = px;
    return (clamp((((wide * 0.5) + 0.5) - (a / _e9)), 0.0, 1.0) + (glow * exp((-(a) * 34.0))));
}

vec3 waves(vec2 uv_2, vec2 q_5, float x_1, Music m_5) {
    vec3 col_2 = vec3(0.0);
    int i_3 = 0;
    float t_8 = m_5.time;
    col_2 = (((m_5.a * exp((-(dot(q_5, q_5)) * 2.6))) * (0.2 + (0.2 * m_5.bass))) + ((m_5.b * exp((-(uv_2.y) * 3.0))) * 0.1));
    bool loop_init_3 = true;
    while(true) {
        if (!loop_init_3) {
            int _e156 = i_3;
            i_3 = (_e156 + 1);
        }
        loop_init_3 = false;
        int _e31 = i_3;
        if ((_e31 < 7)) {
        } else {
            break;
        }
        {
            int _e34 = i_3;
            float n_5 = float(_e34);
            float at_5 = ((x_1 * (1.0 + (0.1 * (6.0 - n_5)))) + (n_5 * 2.1));
            float y_2 = (((((0.36 + (n_5 * 0.095)) + (sin(((at_5 * 2.1) + (t_8 * (0.5 + (0.06 * n_5))))) * (0.032 + (0.07 * m_5.bass)))) + (sin((((at_5 * 4.7) - (t_8 * 0.62)) + n_5)) * (0.012 + (0.04 * m_5.mid)))) + ((sin(((at_5 * 11.0) + (t_8 * 1.3))) * 0.012) * m_5.high)) - ((0.02 * m_5.beat) * sin(((at_5 * 3.0) + n_5))));
            float d_4 = (uv_2.y - y_2);
            vec3 tint_4 = mix(m_5.a, m_5.b, (n_5 / 6.0));
            vec3 body_1 = ((tint_4 * (0.06 + (0.4 * exp((-(max(d_4, 0.0)) * 7.5))))) * (0.7 + (0.05 * n_5)));
            vec3 _e123 = col_2;
            float _e125 = px;
            col_2 = mix(_e123, body_1, (clamp(((d_4 / _e125) + 0.5), 0.0, 1.0) * 0.86));
            vec3 _e135 = col_2;
            float _e142 = thread(d_4, 1.6, 0.25);
            col_2 = (_e135 + (mix(tint_4, vec3(1.0), 0.45) * (_e142 * ((0.22 + (0.4 * m_5.high)) + (0.25 * m_5.beat)))));
        }
    }
    vec3 _e158 = col_2;
    return _e158;
}

vec3 strings(vec2 uv_3, float x_2, Music m_6) {
    vec3 col_3 = vec3(0.0);
    int i_4 = 0;
    float t_9 = m_6.time;
    float room = exp(((-(x_2) * x_2) * 0.6));
    float wide_2 = (((0.06 + (0.17 * m_6.bass)) + (0.05 * m_6.beat)) * room);
    float fine_1 = ((0.022 + (0.08 * m_6.mid)) * room);
    float _e34 = sq(((uv_3.y - 0.5) * 3.2));
    col_3 = ((mix(m_6.a, m_6.b, uv_3.x) * exp(-(_e34))) * 0.1);
    if ((abs((uv_3.y - 0.5)) > ((0.3 + wide_2) + fine_1))) {
        vec3 _e49 = col_3;
        return _e49;
    }
    bool loop_init_4 = true;
    while(true) {
        if (!loop_init_4) {
            int _e134 = i_4;
            i_4 = (_e134 + 1);
        }
        loop_init_4 = false;
        int _e52 = i_4;
        if ((_e52 < 18)) {
        } else {
            break;
        }
        {
            int _e55 = i_4;
            float n_6 = ((float(_e55) - 8.5) / 8.5);
            float s = (((x_2 * 2.3) + (t_9 * 0.55)) + (n_6 * 1.5));
            float u_1 = (((x_2 * 5.3) - (t_9 * 0.8)) + (n_6 * 2.6));
            float y_3 = (((0.5 + ((n_6 * 0.17) * (1.0 - (0.72 * room)))) + (sin(s) * wide_2)) + (sin(u_1) * fine_1));
            float slope_1 = (((cos(s) * wide_2) * 2.3) + ((cos(u_1) * fine_1) * 5.3));
            float d_5 = ((uv_3.y - y_3) / sqrt((1.0 + (slope_1 * slope_1))));
            vec3 _e108 = col_3;
            float _e118 = thread(d_5, 1.3, 0.13);
            col_3 = (_e108 + (((mix(m_6.a, m_6.b, ((n_6 * 0.5) + 0.5)) * _e118) * (0.42 + (0.5 * m_6.high))) * (1.0 - (0.45 * abs(n_6)))));
        }
    }
    vec3 _e136 = col_3;
    return _e136;
}

vec3 silk(vec2 q_6, Music m_7) {
    vec2 p_3 = vec2(0.0);
    int i_5 = 1;
    float t_10 = m_7.time;
    p_3 = (q_6 * 1.25);
    bool loop_init_5 = true;
    while(true) {
        if (!loop_init_5) {
            int _e49 = i_5;
            i_5 = (_e49 + 1);
        }
        loop_init_5 = false;
        int _e8 = i_5;
        if ((_e8 < 6)) {
        } else {
            break;
        }
        {
            int _e11 = i_5;
            float n_7 = float(_e11);
            vec2 _e13 = p_3;
            float _e15 = p_3.y;
            float _e27 = p_3.x;
            p_3 = (_e13 + ((vec2(sin(((((n_7 * _e15) * 1.5) + (t_10 * 0.31)) + (n_7 * 0.7))), cos(((((n_7 * _e27) * 1.4) + (t_10 * 0.27)) + (n_7 * 1.3)))) * (0.52 + (0.14 * m_7.bass))) / vec2(n_7)));
        }
    }
    float _e52 = p_3.x;
    float _e56 = p_3.y;
    float fold_1 = (0.5 + (0.5 * sin(((_e52 * 2.1) + (_e56 * 1.7)))));
    float _e66 = p_3.x;
    float _e70 = p_3.y;
    float edge_1 = pow((1.0 - abs(sin(((_e66 * 1.3) - (_e70 * 1.9))))), 7.0);
    float _e83 = p_3.y;
    vec3 tint_5 = mix(m_7.a, m_7.b, (0.5 + (0.5 * sin(((_e83 * 1.4) + 0.6)))));
    return (((tint_5 * (0.05 + ((0.5 * fold_1) * fold_1))) * (0.72 + (0.35 * m_7.mid))) + ((mix(tint_5, vec3(1.0), 0.5) * edge_1) * ((0.16 + (0.35 * m_7.high)) + (0.22 * m_7.beat))));
}

vec3 ripples(vec2 q_7, Music m_8) {
    vec3 col_4 = vec3(0.0);
    int i_6 = 0;
    float t_11 = m_8.time;
    col_4 = (((m_8.a * exp((-(dot(q_7, q_7)) * 1.5))) * (0.1 + (0.16 * m_8.bass))) + (m_8.b * 0.03));
    vec3 loud = vec3(m_8.bass, m_8.mid, m_8.high);
    bool loop_init_6 = true;
    while(true) {
        if (!loop_init_6) {
            int _e136 = i_6;
            i_6 = (_e136 + 1);
        }
        loop_init_6 = false;
        int _e27 = i_6;
        if ((_e27 < 3)) {
        } else {
            break;
        }
        {
            int _e30 = i_6;
            float n_8 = float(_e30);
            int _e61 = i_6;
            vec2 c_4 = ((_e61 == 0) ? vec2(0.0) : vec2(((1.15 - (0.75 * (n_8 - 1.0))) + (0.12 * sin(((t_11 * 0.13) + (n_8 * 2.0))))), (((n_8 - 1.5) * 0.7) + (0.1 * cos(((t_11 * 0.17) + n_8))))));
            float r_5 = length((q_7 - c_4));
            float v = (((r_5 * (30.0 + (10.0 * n_8))) * (1.0 + (0.25 * r_5))) - (t_11 * (2.6 + (0.5 * n_8))));
            int _e90 = i_6;
            float far_3 = (exp((-(r_5) * (1.15 + (0.9 * n_8)))) * (0.34 + (0.85 * loud[_e90])));
            vec3 tint_6 = mix(m_8.a, m_8.b, clamp(((n_8 * 0.45) + (r_5 * 0.45)), 0.0, 1.0));
            float crest = (0.5 + (0.5 * cos(v)));
            vec3 _e113 = col_4;
            col_4 = (_e113 + (((tint_6 * far_3) * ((0.16 * crest) + (0.5 * pow(crest, 9.0)))) + (((mix(tint_6, vec3(1.0), 0.6) * far_3) * pow(crest, 60.0)) * 0.4)));
        }
    }
    float _e149 = sq((((length(q_7) - 0.24) - ((1.0 - m_8.beat) * 0.95)) * 12.0));
    float ring_1 = (exp(-(_e149)) * m_8.beat);
    vec3 _e154 = col_4;
    return (_e154 + ((m_8.a * ring_1) * 0.5));
}

vec3 scope(vec2 uv_4, float x_3, Music m_9) {
    vec3 col_5 = vec3(0.0);
    int i_7 = 0;
    float t_12 = m_9.time;
    float hold = cos((clamp((uv_4.x - 0.5), -0.5, 0.5) * 3.14159));
    float env = (hold * hold);
    vec4 loud_1 = vec4(m_9.bass, m_9.mid, m_9.high, m_9.bass);
    bool loop_init_7 = true;
    while(true) {
        if (!loop_init_7) {
            int _e140 = i_7;
            i_7 = (_e140 + 1);
        }
        loop_init_7 = false;
        int _e24 = i_7;
        if ((_e24 < 4)) {
        } else {
            break;
        }
        {
            int _e27 = i_7;
            float n_9 = float(_e27);
            float s_1 = (((x_3 * (6.0 + (1.7 * n_9))) + (t_12 * (2.0 + (0.5 * n_9)))) + (n_9 * 1.3));
            float u_2 = ((x_3 * (15.0 + (5.0 * n_9))) - (t_12 * 3.1));
            int _e51 = i_7;
            float a_1 = (env * (0.028 + (0.22 * loud_1[_e51])));
            float b = (env * (0.006 + (0.055 * m_9.high)));
            float slope_2 = (((cos(s_1) * a_1) * (6.0 + (1.7 * n_9))) + ((cos(u_2) * b) * (15.0 + (5.0 * n_9))));
            float d_6 = ((((uv_4.y - 0.5) - (sin(s_1) * a_1)) - (sin(u_2) * b)) / sqrt((1.0 + (slope_2 * slope_2))));
            vec3 tint_7 = mix(m_9.a, m_9.b, (n_9 / 3.0));
            vec3 _e98 = col_5;
            float _e108 = thread(d_6, (2.6 - (0.4 * n_9)), 0.0);
            col_5 = (_e98 + (((mix(tint_7, vec3(1.0), 0.4) * _e108) * (0.85 - (0.15 * n_9))) + ((tint_7 * ((exp((-(abs(d_6)) * 30.0)) * 0.42) + (exp((-(abs(d_6)) * 7.0)) * 0.13))) * (1.0 + (0.6 * m_9.beat)))));
        }
    }
    vec3 _e142 = col_5;
    return _e142;
}

float ridge(float x_4, float n, Music m_10) {
    float _e15 = noise(vec2(((x_4 * 5.5) + (n * 7.3)), ((m_10.time * 0.35) + (n * 1.9))));
    float _e26 = noise(vec2(((x_4 * 17.0) - (n * 3.1)), ((m_10.time * 0.7) + n)));
    return ((((_e15 * _e15) * _e15) * ((0.12 + (0.42 * m_10.bass)) + (0.06 * m_10.beat))) + (_e26 * (0.012 + (0.06 * m_10.mid))));
}

vec3 ridges(vec2 uv_5, float x_5, Music m_11) {
    vec3 col_6 = vec3(0.0);
    int i_8 = 0;
    bool local = false;
    float far = 0.0;
    float env_1 = (0.12 + (0.88 * exp(((-(x_5) * x_5) * 1.5))));
    bool loop_init_8 = true;
    while(true) {
        if (!loop_init_8) {
            int _e121 = i_8;
            i_8 = (_e121 + 1);
        }
        loop_init_8 = false;
        int _e17 = i_8;
        if ((_e17 < 17)) {
        } else {
            break;
        }
        {
            int _e20 = i_8;
            float n_10 = float(_e20);
            float y_4 = ((uv_5.y - 0.2) - (n_10 * 0.047));
            if (!((y_4 > 0.12))) {
                local = (y_4 < (-0.1 - (env_1 * (((0.14 + (0.42 * m_11.bass)) + (0.06 * m_11.beat)) + (0.06 * m_11.mid)))));
            } else {
                local = true;
            }
            bool _e51 = local;
            if (_e51) {
                continue;
            }
            float _e52 = ridge(x_5, n_10, m_11);
            float d_7 = (y_4 + (env_1 * _e52));
            far = d_7;
            float _e58 = px;
            if ((abs(d_7) < (26.0 * _e58))) {
                float _e63 = px;
                float _e65 = ridge((x_5 + _e63), n_10, m_11);
                float _e69 = px;
                float slope_3 = ((env_1 * (_e65 - _e52)) / _e69);
                far = (d_7 / sqrt((1.0 + (slope_3 * slope_3))));
            }
            vec3 _e76 = col_6;
            float _e77 = far;
            float _e79 = px;
            col_6 = (_e76 * (1.0 - (clamp(((_e77 / _e79) + 0.5), 0.0, 1.0) * 0.94)));
            vec3 _e91 = col_6;
            float _e101 = far;
            float _e104 = thread(_e101, 1.7, 0.0);
            col_6 = (_e91 + ((mix(mix(m_11.a, m_11.b, (n_10 / 16.0)), vec3(1.0), 0.25) * (_e104 + (0.1 * exp((-(abs(d_7)) * 34.0))))) * (0.3 + (0.6 * env_1))));
        }
    }
    vec3 _e123 = col_6;
    return _e123;
}

vec3 neon(vec2 uv_6, float x_6, Music m_12) {
    vec3 col_7 = vec3(0.0);
    float t_13 = m_12.time;
    float d_8 = (uv_6.y - 0.57);
    col_7 = ((m_12.a * exp((-(abs(d_8)) * 13.0))) * ((0.3 + (0.35 * m_12.bass)) + (0.2 * m_12.beat)));
    if ((d_8 > 0.0)) {
        float z = (0.2 / (d_8 + 0.004));
        vec2 g_2 = vec2(((x_6 * z) * 1.9), ((z * 1.5) + (t_13 * 1.1)));
        float _e53 = px;
        vec2 w = (vec2(((z * 1.9) + (((abs(x_6) * z) * z) * 9.5)), ((z * z) * 7.5)) * _e53);
        vec2 near_3 = abs((fract(g_2) - vec2(0.5)));
        vec2 l = (clamp((vec2(1.0) - (near_3 / ((w * 1.3) + vec2(0.012)))), vec2(0.0), vec2(1.0)) * clamp(((vec2(0.5) / (w + vec2(0.02))) - vec2(0.6)), vec2(0.0), vec2(1.0)));
        vec3 _e89 = col_7;
        col_7 = (_e89 + (mix(m_12.b, m_12.a, clamp((1.0 - (d_8 * 2.4)), 0.0, 1.0)) * ((max(l.x, l.y) * (0.55 + (0.35 * m_12.mid))) + 0.035)));
    } else {
        vec2 s_2 = vec2(x_6, (uv_6.y - (0.57 - 0.2)));
        float r_6 = ((length(s_2) - 0.27) - (0.012 * m_12.beat));
        float low = ((s_2.y + 0.05) / 0.25);
        float gap = step(fract(((s_2.y * 17.0) - (t_13 * 0.12))), (low * 0.62));
        vec3 _e140 = col_7;
        float _e153 = px;
        col_7 = (_e140 + (((mix(m_12.b, m_12.a, clamp((0.5 - (s_2.y * 2.2)), 0.0, 1.0)) * clamp((0.5 - (r_6 / _e153)), 0.0, 1.0)) * (1.0 - gap)) * 0.72));
        vec3 _e167 = col_7;
        col_7 = (_e167 + ((m_12.a * exp((-(max(r_6, 0.0)) * 9.0))) * (0.12 + (0.12 * m_12.bass))));
        vec2 g_3 = (vec2(x_6, uv_6.y) * 40.0);
        vec2 at_6 = (fract(g_3) - vec2(0.5));
        float _e192 = hash(floor(g_3));
        vec3 _e193 = col_7;
        col_7 = (_e193 + vec3((((step(0.95, _e192) * exp((-(dot(at_6, at_6)) * 170.0))) * (0.4 + (0.5 * sin(((t_13 * 1.4) + (_e192 * 90.0)))))) * step(0.0, r_6))));
    }
    vec3 _e218 = col_7;
    return _e218;
}

vec3 ocean(vec2 uv_7, float x_7, Music m_13) {
    float t_14 = m_13.time;
    float side_1 = (x_7 - 0.42);
    float d_9 = (uv_7.y - 0.44);
    if ((d_9 < 0.0)) {
        float r_7 = length(vec2(side_1, (uv_7.y - 0.2)));
        vec2 g_4 = (vec2(x_7, uv_7.y) * 44.0);
        vec2 at_7 = (fract(g_4) - vec2(0.5));
        float _e25 = hash(floor(g_4));
        float _e29 = px;
        float moon = clamp((((0.075 - r_7) / _e29) + 0.5), 0.0, 1.0);
        float _e40 = noise((vec2(side_1, uv_7.y) * 38.0));
        float spots = (0.85 + (0.15 * _e40));
        return (((((m_13.b * exp((d_9 * 5.0))) * 0.2) + (((mix(m_13.a, vec3(1.0), 0.72) * moon) * 0.85) * spots)) + ((m_13.a * exp((-(max((r_7 - 0.075), 0.0)) * 6.5))) * ((0.24 + (0.16 * m_13.bass)) + (0.12 * m_13.beat)))) + vec3((((step(0.94, _e25) * exp((-(dot(at_7, at_7)) * 200.0))) * (0.35 + (0.35 * sin((t_14 + (_e25 * 80.0)))))) * (1.0 - moon))));
    }
    float z_1 = (0.13 / (d_9 + 0.006));
    vec2 p_17 = vec2(((x_7 * z_1) * 2.4), ((z_1 * 5.0) + (t_14 * 0.35)));
    float _e123 = noise((p_17 + vec2((t_14 * 0.2), 0.0)));
    float _e135 = noise(((p_17 * vec2(2.3, 2.1)) - vec2((t_14 * 0.45), 0.0)));
    float swell = ((_e123 * 0.6) + (_e135 * 0.4));
    float _e148 = sq((side_1 / (0.05 + (d_9 * (0.5 + (0.5 * m_13.bass))))));
    float path = exp(-(_e148));
    float shine = smoothstep((0.52 - (0.12 * m_13.beat)), 0.8, swell);
    return ((((mix(m_13.b, m_13.a, swell) * (0.05 + ((0.2 * swell) * (0.7 + m_13.mid)))) * (0.4 + exp((-(d_9) * 2.5)))) + (((mix(m_13.a, vec3(1.0), 0.55) * shine) * path) * (0.55 + (0.5 * m_13.high)))) + ((m_13.a * shine) * 0.06));
}

vec3 lava(vec2 q_8, Music m_14) {
    float t_15 = m_14.time;
    vec2 p_18 = (q_8 * 1.5);
    float _e9 = noise((p_18 + vec2((t_15 * 0.13))));
    float _e19 = noise((((p_18 * 1.1) + vec2(5.2)) - vec2((t_15 * 0.11))));
    vec2 w_1 = vec2(_e9, _e19);
    float _e33 = mist((((p_18 * 1.1) + (w_1 * 1.9)) + vec2((t_15 * 0.05), (-(t_15) * 0.07))));
    float crack = exp((-(abs((_e33 - 0.5))) * (30.0 - (12.0 * m_14.bass))));
    return ((((m_14.b * pow(w_1.x, 2.0)) * 0.3) + (((m_14.a * _e33) * _e33) * (0.3 + (0.35 * m_14.bass)))) + ((mix(m_14.a, vec3(1.0), 0.3) * crack) * ((0.32 + (0.35 * m_14.mid)) + (0.3 * m_14.beat))));
}

vec3 tunnel(vec2 q_9, Music m_15) {
    float r_8 = (length(q_9) + 0.001);
    float deep_1 = ((0.34 / r_8) + (m_15.time * 0.6));
    float turn = (((atan(q_9.y, q_9.x) / 6.28318) + (0.035 * sin((deep_1 * 0.7)))) * 16.0);
    float ring_2 = abs((fract(deep_1) - 0.5));
    float side_2 = abs((fract(turn) - 0.5));
    float _e41 = px;
    vec2 w_2 = (vec2((0.34 / (r_8 * r_8)), (16.0 / (6.28318 * r_8))) * _e41);
    float l_1 = max(clamp((1.0 - ((0.5 - ring_2) / ((w_2.x * 1.6) + 0.02))), 0.0, 1.0), clamp((1.0 - ((0.5 - side_2) / ((w_2.y * 1.6) + 0.014))), 0.0, 1.0));
    float k_1 = floor(turn);
    float _e79 = hash(vec2(floor(deep_1), (k_1 - (16.0 * floor((k_1 / 16.0))))));
    float lit_1 = ((smoothstep(0.72, 1.0, _e79) * (0.12 + (0.8 * m_15.bass))) + 0.03);
    vec3 tint_8 = mix(m_15.a, m_15.b, (0.5 + (0.5 * sin((deep_1 * 0.8)))));
    return (((tint_8 * ((l_1 * (0.34 + (0.4 * m_15.mid))) + lit_1)) + ((tint_8 * exp((-(r_8) * 5.0))) * (0.2 + (0.4 * m_15.beat)))) * smoothstep(0.03, 0.55, r_8));
}

vec3 rain(vec2 uv_8, float x_8, Music m_16) {
    vec3 col_8 = vec3(0.0);
    int i_9 = 0;
    float t_16 = m_16.time;
    col_8 = ((mix(m_16.a, m_16.b, uv_8.x) * exp((-((1.0 - uv_8.y)) * 5.0))) * ((0.12 + (0.3 * m_16.bass)) + (0.12 * m_16.beat)));
    bool loop_init_9 = true;
    while(true) {
        if (!loop_init_9) {
            int _e131 = i_9;
            i_9 = (_e131 + 1);
        }
        loop_init_9 = false;
        int _e29 = i_9;
        if ((_e29 < 4)) {
        } else {
            break;
        }
        {
            int _e32 = i_9;
            float n_11 = float(_e32);
            float many = (15.0 + (13.0 * n_11));
            float g_5 = (((x_8 + (uv_8.y * 0.05)) * many) + (n_11 * 31.7));
            float _e52 = hash(vec2(floor(g_5), ((n_11 * 7.0) + 1.0)));
            float fall = fract((((uv_8.y * (0.55 + (0.12 * n_11))) - ((t_16 * (0.42 - (0.06 * n_11))) * (0.6 + (0.8 * _e52)))) + (_e52 * 9.0)));
            float drop_1 = (pow(fall, 9.0) * smoothstep(1.0, 0.985, fall));
            float d_10 = ((fract(g_5) - 0.5) / many);
            vec3 tint_9 = mix(m_16.a, m_16.b, fract((_e52 * 7.0)));
            vec3 _e90 = col_8;
            float _e104 = thread(d_10, (2.6 - (0.45 * n_11)), 0.0);
            col_8 = (_e90 + (((((mix(tint_9, vec3(1.0), (0.45 * pow(fall, 30.0))) * drop_1) * (_e104 + (0.3 * exp(((-(abs(d_10)) * 12.0) * many))))) * step(0.34, _e52)) * (0.95 - (0.17 * n_11))) * (0.75 + (0.6 * m_16.high))));
        }
    }
    vec3 _e133 = col_8;
    return _e133;
}

vec3 fireflies(vec2 uv_9, float x_9, Music m_17) {
    vec3 col_9 = vec3(0.0);
    int i_10 = 0;
    float t_17 = m_17.time;
    col_9 = (((m_17.b * exp((-((1.0 - uv_9.y)) * 2.0))) * 0.12) + ((m_17.a * exp((-(uv_9.y) * 3.0))) * 0.06));
    bool loop_init_10 = true;
    while(true) {
        if (!loop_init_10) {
            int _e162 = i_10;
            i_10 = (_e162 + 1);
        }
        loop_init_10 = false;
        int _e28 = i_10;
        if ((_e28 < 4)) {
        } else {
            break;
        }
        {
            int _e31 = i_10;
            float n_12 = float(_e31);
            vec2 g_6 = (((vec2(x_9, uv_9.y) * (2.4 + (1.9 * n_12))) + vec2(((t_17 * 0.05) * (n_12 - 1.4)), (t_17 * (0.05 + (0.03 * n_12))))) + vec2((n_12 * 11.3)));
            vec2 id = floor(g_6);
            float _e59 = hash((id + vec2(n_12)));
            float k_2 = fract((_e59 * 37.0));
            vec2 at_8 = ((fract(g_6) - vec2(0.5)) - (0.17 * vec2(sin(((t_17 * 0.5) + (_e59 * 40.0))), cos(((t_17 * 0.4) + (_e59 * 70.0))))));
            float r_9 = ((0.07 + (0.13 * k_2)) * ((1.0 + ((0.45 * m_17.bass) * k_2)) + (0.15 * m_17.beat)));
            float d_11 = length(at_8);
            float disc = (smoothstep(r_9, (r_9 * 0.86), d_11) * (0.32 + (0.5 * smoothstep((r_9 * 0.4), r_9, d_11))));
            float blink = (0.35 + (0.65 * pow((0.5 + (0.5 * sin(((t_17 * 0.9) + (_e59 * 50.0))))), 2.0)));
            vec3 _e126 = col_9;
            col_9 = (_e126 + (((((mix(m_17.a, m_17.b, fract((_e59 * 11.0))) * ((disc * 0.62) + (exp(((-(d_11) * d_11) * 34.0)) * 0.13))) * blink) * step(0.3, _e59)) * (0.85 + (0.5 * m_17.mid))) / vec3((1.0 + (n_12 * 0.22)))));
        }
    }
    vec3 _e164 = col_9;
    return _e164;
}

vec3 fire(vec2 uv_10, float x_10, Music m_18) {
    vec3 col_10 = vec3(0.0);
    int i_11 = 0;
    float t_18 = m_18.time;
    float up_1 = (1.0 - uv_10.y);
    float _e16 = noise(vec2((x_10 * 3.0), ((uv_10.y * 2.6) + (t_18 * 1.5))));
    float pull_1 = ((_e16 - 0.5) * (0.12 + (0.5 * up_1)));
    float _e34 = noise(vec2(((x_10 + pull_1) * 8.5), ((uv_10.y * 1.7) + (t_18 * 1.35))));
    float _e49 = noise(vec2((((x_10 + pull_1) * 19.0) + 3.0), ((uv_10.y * 3.6) + (t_18 * 2.5))));
    float lick = ((_e34 * 0.6) + (_e49 * 0.4));
    float high = ((0.6 + (0.6 * m_18.bass)) + (0.14 * m_18.beat));
    float heat = clamp((1.0 - (up_1 / (high * (0.1 + ((1.9 * lick) * lick))))), 0.0, 1.0);
    float edge_2 = smoothstep(0.0, 0.16, heat);
    col_10 = ((((mix((m_18.b * 0.55), m_18.a, smoothstep(0.05, 0.55, heat)) * edge_2) * (0.3 + (0.5 * heat))) + ((mix(m_18.a, vec3(1.0), 0.7) * smoothstep(0.5, 1.0, heat)) * 0.2)) + ((m_18.a * exp((-(up_1) * 2.6))) * 0.16));
    bool loop_init_11 = true;
    while(true) {
        if (!loop_init_11) {
            int _e188 = i_11;
            i_11 = (_e188 + 1);
        }
        loop_init_11 = false;
        int _e115 = i_11;
        if ((_e115 < 3)) {
        } else {
            break;
        }
        {
            int _e118 = i_11;
            float n_13 = float(_e118);
            vec2 g_7 = (vec2((x_10 + (0.03 * sin((((uv_10.y * 9.0) + t_18) + n_13)))), (uv_10.y + (t_18 * (0.16 + (0.05 * n_13))))) * (13.0 + (6.0 * n_13)));
            float _e147 = hash((floor(g_7) + vec2((n_13 * 3.0))));
            vec2 at_9 = ((fract(g_7) - vec2(0.5)) - (0.3 * vec2(sin((_e147 * 60.0)), cos((_e147 * 90.0)))));
            vec3 _e162 = col_10;
            col_10 = (_e162 + ((((mix(m_18.a, vec3(1.0), 0.5) * step(0.88, _e147)) * exp((-(dot(at_9, at_9)) * 230.0))) * exp((-(up_1) * 1.7))) * (0.7 + m_18.high)));
        }
    }
    vec3 _e190 = col_10;
    return _e190;
}

vec3 honeycomb(vec2 q_10, Music m_19) {
    vec2 p_19 = (q_10 * 7.5);
    vec2 r_10 = vec2(1.0, 1.7320508);
    vec2 a_2 = ((p_19 - (r_10 * floor((p_19 / r_10)))) - (r_10 * 0.5));
    vec2 s_3 = (p_19 - (r_10 * 0.5));
    vec2 b_1 = ((s_3 - (r_10 * floor((s_3 / r_10)))) - (r_10 * 0.5));
    vec2 g_8 = ((dot(a_2, a_2) < dot(b_1, b_1)) ? a_2 : b_1);
    vec2 id_1 = (p_19 - g_8);
    vec2 v_1 = abs(g_8);
    float edge_3 = (0.5 - max(v_1.x, dot(v_1, vec2(0.5, 0.8660254))));
    float _e46 = hash(floor(((id_1 * vec2(2.0, 1.1547005)) + vec2(0.5))));
    float run = pow((0.5 + (0.5 * sin((((length(id_1) * 1.05) - (m_19.time * 1.7)) + (_e46 * 1.8))))), 4.0);
    float lit_2 = (((run * (0.16 + (0.75 * m_19.bass))) + (smoothstep(0.8, 1.0, _e46) * (0.1 + (0.7 * m_19.high)))) + ((0.25 * m_19.beat) * exp((-(length(id_1)) * 0.45))));
    vec3 tint_10 = mix(m_19.a, m_19.b, clamp(((0.5 + (id_1.x * 0.06)) + ((_e46 - 0.5) * 0.5)), 0.0, 1.0));
    float _e107 = px;
    float line = clamp((1.0 - (edge_3 / ((_e107 * 7.5) * 1.4))), 0.0, 1.0);
    return (((((tint_10 * lit_2) * (0.35 + (0.65 * smoothstep(0.4, 0.0, edge_3)))) * smoothstep(0.02, 0.06, edge_3)) + ((tint_10 * line) * 0.2)) + (((mix(tint_10, vec3(1.0), 0.4) * exp((-(edge_3) * 30.0))) * lit_2) * 0.5));
}

vec3 kaleidoscope(vec2 q_11, Music m_20) {
    float t_19 = m_20.time;
    float r_11 = length(q_11);
    float k_3 = (abs((fract(((atan(q_11.y, q_11.x) + (t_19 * 0.05)) / 0.5235983)) - 0.5)) * 0.5235983);
    vec2 p_20 = (vec2(cos(k_3), sin(k_3)) * (r_11 + (0.02 * m_20.beat)));
    float v_2 = (((sin(((p_20.x * 12.0) - (t_19 * 0.8))) + sin(((p_20.y * 19.0) + (t_19 * 0.5)))) + sin((((p_20.x + p_20.y) * 9.0) + (t_19 * 0.4)))) + sin(((length((p_20 - vec2(0.4, 0.1))) * 21.0) - (t_19 * 1.1))));
    float line_1 = exp((-(abs(v_2)) * (4.2 - (2.0 * m_20.mid))));
    vec3 tint_11 = mix(m_20.a, m_20.b, (0.5 + (0.5 * sin((((v_2 * 1.2) + (r_11 * 5.0)) - (t_19 * 0.3))))));
    return ((tint_11 * ((0.05 + (0.13 * (0.5 + ((0.5 * v_2) * 0.25)))) + (0.12 * m_20.bass))) + (((mix(tint_11, vec3(1.0), 0.25) * line_1) * ((0.34 + (0.45 * m_20.bass)) + (0.2 * m_20.beat))) * exp((-(r_11) * 0.6))));
}

vec3 smoke(vec2 q_12, Music m_21) {
    float t_20 = m_21.time;
    float _e11 = mist(((q_12 * 1.5) + vec2((t_20 * 0.05), (t_20 * 0.09))));
    vec2 p_21 = ((q_12 * 1.7) + vec2((_e11 * 1.9), ((t_20 * 0.14) + (_e11 * 1.2))));
    float _e23 = mist(p_21);
    float r_12 = length(q_12);
    float _e32 = mist((p_21 - ((q_12 / vec2((r_12 + 0.2))) * 0.22)));
    float lit_3 = clamp((0.5 + ((_e23 - _e32) * 2.6)), 0.0, 1.0);
    float lamp = ((exp(((-(r_12) * r_12) * 1.1)) * ((0.7 + (0.8 * m_21.bass)) + (0.4 * m_21.beat))) + (exp((-(dot((q_12 - vec2(1.35, 0.15)), (q_12 - vec2(1.35, 0.15)))) * 1.3)) * (0.5 + (0.5 * m_21.mid))));
    float thick = smoothstep(0.24, 0.72, _e23);
    return (((mix(m_21.b, m_21.a, lit_3) * thick) * (0.1 + (lamp * (0.2 + ((0.75 * lit_3) * lit_3))))) + ((m_21.a * exp(((-(r_12) * r_12) * 6.0))) * 0.12));
}

vec3 galaxy(vec2 q_13, Music m_22) {
    vec3 col_11 = vec3(0.0);
    int i_12 = 0;
    float t_21 = m_22.time;
    vec2 e_1 = ((mat2x2(vec2(0.94, 0.34), vec2(-0.34, 0.94)) * q_13) * vec2(0.8, 1.25));
    float r_13 = length(e_1);
    float arm = (0.5 + (0.5 * cos((((2.0 * atan(e_1.y, e_1.x)) + (5.0 * log((r_13 + 0.07)))) - (t_21 * 0.22)))));
    float c_5 = cos((t_21 * 0.03));
    float s_4 = sin((t_21 * 0.03));
    vec2 g_9 = vec2(((e_1.x * c_5) - (e_1.y * s_4)), ((e_1.x * s_4) + (e_1.y * c_5)));
    float _e54 = mist((g_9 * 5.0));
    vec3 tint_12 = mix(m_22.a, m_22.b, smoothstep(0.1, 0.95, r_13));
    col_11 = (((((tint_12 * (0.08 + pow(arm, 2.2))) * exp((-(r_13) * 1.7))) * (0.12 + ((1.15 * _e54) * _e54))) * (1.1 + (0.9 * m_22.bass))) + ((mix(m_22.a, vec3(1.0), 0.5) * exp(((-(r_13) * r_13) * 11.0))) * (0.35 + (0.35 * m_22.beat))));
    bool loop_init_12 = true;
    while(true) {
        if (!loop_init_12) {
            int _e166 = i_12;
            i_12 = (_e166 + 1);
        }
        loop_init_12 = false;
        int _e104 = i_12;
        if ((_e104 < 2)) {
        } else {
            break;
        }
        {
            int _e107 = i_12;
            float n_14 = float(_e107);
            vec2 k_4 = ((g_9 * (30.0 + (24.0 * n_14))) + vec2((n_14 * 9.1)));
            float _e119 = hash(floor(k_4));
            vec2 at_10 = (fract(k_4) - vec2(0.5));
            vec3 _e124 = col_11;
            col_11 = (_e124 + ((((mix(vec3(1.0), tint_12, 0.4) * step((0.83 - ((0.22 * arm) * exp(-(r_13)))), _e119)) * exp((-(dot(at_10, at_10)) * (90.0 + (60.0 * n_14))))) * ((0.35 + (0.4 * sin(((t_21 * 1.3) + (_e119 * 70.0))))) + (0.5 * m_22.high))) * 0.8));
        }
    }
    vec3 _e168 = col_11;
    return _e168;
}

vec3 hot(vec2 p_4, float r, Music m_23) {
    vec2 dir_3 = (p_4 / vec2(max(r, 0.0001)));
    float t_22 = (m_23.time * 0.32);
    vec2 d_12 = vec2(((dir_3.x * cos(t_22)) + (dir_3.y * sin(t_22))), ((dir_3.y * cos(t_22)) - (dir_3.x * sin(t_22))));
    vec2 e_2 = vec2(((dir_3.x * cos((t_22 * 0.6))) + (dir_3.y * sin((t_22 * 0.6)))), ((dir_3.y * cos((t_22 * 0.6))) - (dir_3.x * sin((t_22 * 0.6)))));
    float _e60 = noise(vec2(((r * 21.0) + (d_12.x * 1.3)), ((d_12.y * 1.7) + 6.0)));
    float _e75 = noise(vec2(((r * 52.0) - (e_2.y * 1.6)), ((e_2.x * 2.6) + 19.0)));
    float gas_1 = ((_e60 * 0.6) + (_e75 * 0.4));
    float band = (smoothstep(0.31, 0.39, r) * exp((-(max((r - 0.38), 0.0)) * (3.6 - (1.2 * m_23.bass)))));
    float side_3 = (0.72 - (0.42 * dir_3.x));
    float heat_1 = ((band * side_3) * (0.14 + ((2.3 * gas_1) * gas_1)));
    return (mix(mix(m_23.b, m_23.a, smoothstep(1.0, 0.45, r)), vec3(1.0), ((0.6 * smoothstep(0.62, 0.33, r)) * gas_1)) * heat_1);
}

vec3 black_hole(vec2 q_14, Music m_24) {
    vec3 col_12 = vec3(0.0);
    vec2 p_22 = (mat2x2(vec2(0.98, 0.17), vec2(-0.17, 0.98)) * q_14);
    float r_14 = length(p_22);
    float out_2 = smoothstep((0.27 - 0.003), (0.27 + 0.008), r_14);
    vec2 far_4 = (q_14 * (1.0 - (0.085 / ((r_14 * r_14) + 0.03))));
    vec2 g_10 = ((far_4 * 34.0) + vec2(7.0));
    float _e31 = hash(floor(g_10));
    vec2 at_11 = (fract(g_10) - vec2(0.5));
    col_12 = (((vec3(1.0) * step(0.93, _e31)) * exp((-(dot(at_11, at_11)) * 210.0))) * (0.45 + (0.35 * sin(((m_24.time * 1.2) + (_e31 * 80.0))))));
    vec3 _e60 = col_12;
    col_12 = (_e60 + ((mix(m_24.a, m_24.b, clamp(r_14, 0.0, 1.0)) * exp((-(r_14) * 2.7))) * (0.3 + (0.35 * m_24.bass))));
    float loud_2 = ((1.05 + (0.75 * m_24.bass)) + (0.35 * m_24.beat));
    float bent = (0.33 + ((r_14 - 0.27) * 1.9));
    vec3 _e93 = col_12;
    vec3 _e97 = hot(((p_22 / vec2(r_14)) * bent), bent, m_24);
    col_12 = (_e93 + (((_e97 * exp((-((r_14 - 0.27)) * 6.5))) * loud_2) * (0.62 - ((0.3 * p_22.y) / r_14))));
    vec3 _e113 = col_12;
    col_12 = (_e113 + (((mix(m_24.a, vec3(1.0), 0.55) * exp((-(abs(((r_14 - 0.27) - 0.012))) * 95.0))) * ((0.75 + (0.45 * m_24.high)) + (0.5 * m_24.beat))) * (0.8 - ((0.35 * p_22.x) / r_14))));
    vec3 _e146 = col_12;
    col_12 = (_e146 * out_2);
    vec2 flat_ = vec2(p_22.x, (p_22.y * 4.6));
    float d_13 = length(flat_);
    vec3 _e154 = col_12;
    vec3 _e155 = hot(flat_, d_13, m_24);
    return (_e154 + ((_e155 * loud_2) * mix(1.0, smoothstep(-0.02, 0.05, p_22.y), (1.0 - out_2))));
}

vec3 edges(vec2 p_5, vec2 half_, Music m_25) {
    float t_23 = m_25.time;
    vec2 c_6 = ((abs(p_5) - half_) + vec2(0.1));
    float d_14 = ((0.1 - length(max(c_6, vec2(0.0)))) - min(max(c_6.x, c_6.y), 0.0));
    vec2 dir_4 = normalize((p_5 / half_));
    float _e35 = noise((((dir_4 * 1.6) + vec2((t_23 * 0.21), (-(t_23) * 0.16))) + vec2(8.0)));
    float _e47 = noise((((dir_4 * 4.2) - vec2((t_23 * 0.33), (t_23 * 0.27))) + vec2(21.0)));
    float deep_2 = (((0.018 + ((0.11 * _e35) * _e35)) + ((0.07 * m_25.bass) * _e47)) + (0.02 * m_25.beat));
    float _e76 = noise((((dir_4 * 1.1) + vec2((-(t_23) * 0.12), (t_23 * 0.15))) + vec2(3.0)));
    vec3 tint_13 = mix(m_25.a, m_25.b, smoothstep(0.25, 0.75, _e76));
    float near_4 = max(d_14, 0.0);
    return ((tint_13 * ((exp((-(near_4) / deep_2)) * ((0.34 + (0.4 * m_25.bass)) + (0.25 * m_25.beat))) + (exp((-(near_4) / (deep_2 * 4.0))) * 0.26))) + ((mix(tint_13, vec3(1.0), 0.6) * exp((-(near_4) * 150.0))) * ((0.15 + ((0.6 * _e47) * _e47)) + (0.4 * m_25.high))));
}

vec3 ring(vec2 q_15, Music m_26) {
    vec3 col_13 = vec3(0.0);
    int i_13 = 0;
    float t_24 = m_26.time;
    float r_15 = length(q_15);
    float turn_1 = atan(q_15.y, q_15.x);
    vec3 loud_3 = vec3(m_26.bass, m_26.mid, m_26.high);
    vec3 around_1 = mix(m_26.a, m_26.b, (0.5 + (0.5 * sin((turn_1 + (t_24 * 0.35))))));
    col_13 = (around_1 * ((exp((-(abs((r_15 - 0.37))) * 8.5)) * ((0.2 + (0.26 * m_26.bass)) + (0.14 * m_26.beat))) + (exp((-(r_15) * 1.7)) * 0.1)));
    if ((abs((r_15 - 0.37)) < 0.22)) {
        bool loop_init_13 = true;
        while(true) {
            if (!loop_init_13) {
                int _e177 = i_13;
                i_13 = (_e177 + 1);
            }
            loop_init_13 = false;
            int _e55 = i_13;
            if ((_e55 < 9)) {
            } else {
                break;
            }
            {
                int _e58 = i_13;
                float n_15 = float(_e58);
                int _e60 = i_13;
                float k_5 = (3.0 + float((_e60 % 4)));
                int _e72 = i_13;
                float s_5 = (((k_5 * turn_1) + ((t_24 * (0.5 + (0.07 * n_15))) * (((_e72 % 2) == 0) ? 1.0 : -1.0))) + (n_15 * 1.7));
                float u_3 = ((((k_5 + 4.0) * turn_1) - (t_24 * 0.8)) + (n_15 * 2.9));
                int _e98 = i_13;
                float a_3 = ((0.012 + (0.0025 * n_15)) + (0.036 * loud_3[(_e98 % 3)]));
                float b_2 = (0.004 + (0.018 * m_26.high));
                float slope_4 = ((((cos(s_5) * a_3) * k_5) + ((cos(u_3) * b_2) * (k_5 + 4.0))) / max(r_15, 0.1));
                float d_15 = (((((r_15 - 0.37) - (0.012 * m_26.beat)) - (sin(s_5) * a_3)) - (sin(u_3) * b_2)) / sqrt((1.0 + (slope_4 * slope_4))));
                vec3 tint_14 = mix(m_26.a, m_26.b, (0.5 + (0.5 * sin(((turn_1 + (t_24 * 0.35)) + (n_15 * 0.5))))));
                vec3 _e153 = col_13;
                float _e160 = thread(d_15, 1.5, 0.16);
                int _e162 = i_13;
                col_13 = (_e153 + ((mix(tint_14, vec3(1.0), 0.35) * _e160) * ((0.42 + (0.45 * loud_3[(_e162 % 3)])) + (0.2 * m_26.beat))));
            }
        }
    }
    vec3 _e179 = col_13;
    float _e190 = sq((((r_15 - 0.45) - ((1.0 - m_26.beat) * 0.6)) * 22.0));
    return (_e179 + ((((around_1 * exp(-(_e190))) * m_26.beat) * m_26.beat) * 0.55));
}

vec3 foil(vec2 q_16, Music m_27) {
    float t_25 = m_27.time;
    vec2 p_23 = (q_16 * 0.95);
    float _e12 = mist(((p_23 * 1.3) + vec2((t_25 * 0.06), 3.0)));
    float _e21 = mist(((p_23 * 1.3) + vec2(9.0, (-(t_25) * 0.05))));
    vec2 w_3 = vec2(_e12, _e21);
    float v_3 = (dot((p_23 + (w_3 * 1.25)), vec2(0.75, 0.66)) + (t_25 * 0.035));
    vec3 film_1 = (vec3(0.5) + (0.5 * cos((6.28318 * (vec3((v_3 * 1.35)) + vec3(0.0, 0.33, 0.67))))));
    vec3 own = mix(m_27.a, m_27.b, (0.5 + (0.5 * sin((v_3 * 5.2)))));
    float fold_2 = (0.5 + (0.5 * sin(((v_3 * 9.5) + (w_3.x * 5.0)))));
    float shine_1 = pow(fold_2, 26.0);
    return (((mix(own, film_1, 0.45) * (0.05 + ((0.62 * fold_2) * fold_2))) * ((0.75 + (0.45 * m_27.mid)) + (0.2 * m_27.bass))) + ((mix(own, vec3(1.0), 0.6) * shine_1) * ((0.3 + (0.4 * m_27.high)) + (0.24 * m_27.beat))));
}

vec3 flare(vec2 q_17, Music m_28) {
    vec3 col_14 = vec3(0.0);
    int i_14 = 0;
    int i_15 = 0;
    float t_26 = m_28.time;
    float r_16 = length(q_17);
    float lit_4 = ((0.95 + (0.7 * m_28.bass)) + (0.7 * m_28.beat));
    float x_26 = abs(q_17.x);
    col_14 = ((((((m_28.a * exp((-(abs(q_17.y)) * (30.0 - (12.0 * m_28.beat))))) * exp((-(x_26) * 0.95))) * 0.7) * lit_4) + (((mix(m_28.a, vec3(1.0), 0.75) * exp((-(abs(q_17.y)) * 210.0))) * exp((-(x_26) * 1.5))) * lit_4)) + ((mix(m_28.a, m_28.b, 0.35) * exp((-(r_16) * 2.4))) * (0.5 + (0.3 * m_28.bass))));
    bool loop_init_14 = true;
    while(true) {
        if (!loop_init_14) {
            int _e121 = i_14;
            i_14 = (_e121 + 1);
        }
        loop_init_14 = false;
        int _e73 = i_14;
        if ((_e73 < 4)) {
        } else {
            break;
        }
        {
            int _e76 = i_14;
            float n_16 = float(_e76);
            float y_5 = ((q_17.y - ((n_16 - 1.5) * 0.17)) - (0.02 * sin(((t_26 * 0.3) + (n_16 * 2.0)))));
            vec3 _e93 = col_14;
            col_14 = (_e93 + ((((mix(m_28.a, m_28.b, (n_16 / 3.0)) * exp((-(abs(y_5)) * 75.0))) * exp((-(x_26) * (1.9 + (0.3 * n_16))))) * 0.34) * (0.5 + m_28.mid)));
        }
    }
    vec2 way = vec2(cos((0.5 + (0.22 * sin((t_26 * 0.11))))), sin((0.5 + (0.22 * sin((t_26 * 0.11))))));
    bool loop_init_15 = true;
    while(true) {
        if (!loop_init_15) {
            int _e197 = i_15;
            i_15 = (_e197 + 1);
        }
        loop_init_15 = false;
        int _e142 = i_15;
        if ((_e142 < 6)) {
        } else {
            break;
        }
        {
            int _e145 = i_15;
            float n_17 = float(_e145);
            float far_5 = (((n_17 - 2.5) * 0.3) + (0.08 * sin((n_17 * 5.0))));
            float size_4 = (0.045 + (0.055 * (0.5 + (0.5 * sin((n_17 * 2.7))))));
            float d_16 = length((q_17 - ((way * far_5) * 1.35)));
            vec3 _e173 = col_14;
            col_14 = (_e173 + ((((mix(m_28.b, m_28.a, fract((n_17 * 0.37))) * smoothstep(size_4, (size_4 * 0.86), d_16)) * (0.25 + (0.75 * smoothstep((size_4 * 0.3), size_4, d_16)))) * 0.3) * lit_4));
        }
    }
    vec3 _e199 = col_14;
    return _e199;
}

vec3 beams(vec2 p_6, Music m_29) {
    vec3 col_15 = vec3(0.0);
    int i_16 = 0;
    float t_27 = m_29.time;
    float lit_5 = ((0.62 + (0.4 * m_29.bass)) + (0.35 * m_29.beat));
    float _e25 = sq((p_6.x * 1.1));
    col_15 = ((((mix(m_29.a, m_29.b, 0.4) * exp((-(p_6.y) * 5.0))) * exp(-(_e25))) * 0.5) * lit_5);
    bool loop_init_16 = true;
    while(true) {
        if (!loop_init_16) {
            int _e125 = i_16;
            i_16 = (_e125 + 1);
        }
        loop_init_16 = false;
        int _e35 = i_16;
        if ((_e35 < 3)) {
        } else {
            break;
        }
        {
            int _e38 = i_16;
            float n_18 = (float(_e38) - 1.0);
            vec2 lamp_1 = vec2((n_18 * 0.34), -0.14);
            float lean = ((-(n_18) * 0.2) + (0.12 * sin(((t_27 * 0.21) + (n_18 * 2.1)))));
            vec2 way_1 = vec2(sin(lean), cos(lean));
            vec2 d_17 = (p_6 - lamp_1);
            float along_1 = max(dot(d_17, way_1), 0.0);
            float off = (abs(((d_17.x * way_1.y) - (d_17.y * way_1.x))) / (0.03 + (along_1 * 0.27)));
            float _e91 = mist(vec2(((p_6.x * 3.0) + (n_18 * 5.0)), ((p_6.y * 3.0) - (t_27 * 0.09))));
            float dust = (0.72 + (0.5 * _e91));
            vec3 tint_15 = mix(mix(m_29.a, m_29.b, (0.5 + (0.5 * n_18))), vec3(1.0), 0.18);
            vec3 _e107 = col_15;
            float _e108 = sq(off);
            col_15 = (_e107 + (((((tint_15 * exp((-(_e108) * 1.7))) * exp((-(along_1) * 1.25))) * dust) * lit_5) * 0.85));
        }
    }
    vec3 _e127 = col_15;
    float _e135 = sq((p_6.x * 1.5));
    float _e142 = sq(((p_6.y - 1.0) * 7.0));
    return (_e127 + (((mix(m_29.a, m_29.b, 0.5) * exp((-(_e135) - _e142))) * 0.34) * lit_5));
}

vec4 record(vec2 uv_11, float tall, Music m_30) {
    vec3 col_16 = vec3(0.0);
    vec2 p_24 = ((uv_11 * 2.0) - vec2(1.0));
    float r_17 = length(p_24);
    float px_1 = (tall * 0.5);
    float angle = atan(p_24.y, p_24.x);
    float sway = (sin(m_30.time) * 0.035);
    float wedge = (pow(abs(cos(((angle + 0.85) + sway))), 26.0) + (0.55 * pow(abs(cos(((angle - 0.62) - (sway * 0.6)))), 40.0)));
    float groove = (0.5 + (0.5 * sin(((r_17 * px_1) * 2.0))));
    float songs = smoothstep(0.012, 0.0, (abs((fract(((r_17 * 5.2) + 0.1)) - 0.5)) / 5.2));
    float track = (smoothstep(0.5, 0.53, r_17) * smoothstep(0.975, 0.955, r_17));
    col_16 = (vec3(0.028) + vec3(((0.02 * groove) * track)));
    vec3 tint_16 = mix(vec3(1.0), mix(m_30.a, m_30.b, clamp(((p_24.x * 0.5) + 0.5), 0.0, 1.0)), 0.55);
    vec3 _e88 = col_16;
    col_16 = (_e88 + ((((tint_16 * wedge) * ((0.2 + (0.16 * groove)) + (0.16 * m_30.bass))) * track) * (1.0 - (0.75 * songs))));
    vec3 _e106 = col_16;
    col_16 = (_e106 + (vec3(0.14) * smoothstep(0.012, 0.0, abs((r_17 - 0.985)))));
    vec3 _e117 = col_16;
    return (vec4(_e117, 1.0) * clamp((((1.0 - r_17) * px_1) + 0.5), 0.0, 1.0));
}

vec3 film(vec3 c) {
    return clamp(((c * ((2.51 * c) + vec3(0.03))) / ((c * ((2.43 * c) + vec3(0.59))) + vec3(0.14))), vec3(0.0), vec3(1.0));
}

float clouds(vec2 p_7) {
    mat2x2 turn_2 = mat2x2(vec2(1.62, 1.18), vec2(-1.18, 1.62));
    vec2 b_3 = ((turn_2 * p_7) + vec2(3.1));
    vec2 c_7 = ((turn_2 * b_3) + vec2(7.7));
    vec2 d_18 = ((turn_2 * c_7) + vec2(1.3));
    float _e20 = noise(p_7);
    float _e23 = noise(b_3);
    float _e27 = noise(c_7);
    float _e31 = noise(d_18);
    return ((((_e20 * 0.52) + (_e23 * 0.27)) + (_e27 * 0.14)) + (_e31 * 0.07));
}

float road_bend(float down) {
    return (0.3 * exp((-(down) * 7.5)));
}

vec2 trail(vec2 p_8, float side, float up, float bend, float wide_1) {
    float down_1 = (p_8.y / (1.0 - up));
    float slope_5 = ((side - (7.5 * bend)) / (1.0 - up));
    float off_1 = (abs(((p_8.x - bend) - (side * down_1))) / sqrt((1.0 + (slope_5 * slope_5))));
    float _e27 = px;
    float w_4 = ((wide_1 * down_1) + (_e27 * 0.6));
    if ((off_1 > (w_4 * 40.0))) {
        return vec2(0.0);
    }
    float _e37 = sq((off_1 / w_4));
    float _e42 = px;
    return vec2((exp(-(_e37)) * min((((wide_1 * down_1) / _e42) * 1.6), 1.0)), exp((-(off_1) / (w_4 * 7.0))));
}

float star(vec2 g) {
    vec2 cell_1 = floor(g);
    float _e9 = hash((cell_1 + vec2(11.0)));
    float _e13 = hash((cell_1 + vec2(53.0)));
    vec2 at_12 = ((fract(g) - vec2(0.2)) - (0.6 * vec2(_e9, _e13)));
    float _e18 = hash(cell_1);
    float much_1 = (max((_e18 - 0.93), 0.0) / 0.07);
    return ((exp((-(dot(at_12, at_12)) * 110.0)) * much_1) * much_1);
}

vec3 road(vec2 uv_12, float x_11, vec2 pixel, Music m_31) {
    vec3 col_17 = vec3(0.0);
    int i_17 = 0;
    vec2 t = vec2(0.0);
    vec2 below = vec2(0.0);
    int i_18 = 0;
    bool local_1 = false;
    bool local_2 = false;
    bool local_3 = false;
    float k = 0.0;
    bool local_4 = false;
    bool local_5 = false;
    vec2 p_25 = vec2(x_11, (uv_12.y - ROAD_SKY));
    float way_2 = (m_31.time * 9.0);
    vec3 amber = vec3(1.0, 0.62, 0.28);
    vec3 dusk = mix(m_31.a, vec3(0.95, 0.5, 0.3), 0.25);
    vec3 night = ((m_31.b * 0.045) + vec3(0.006, 0.009, 0.018));
    float dome = exp((-(length(vec2(((p_25.x - 0.3) * 0.75), (p_25.y * 2.0)))) * 3.4));
    vec3 haze = ((dusk * (0.1 + (0.42 * dome))) * (0.9 + (0.2 * m_31.bass)));
    if ((p_25.y < 0.0)) {
        float h_3 = -(p_25.y);
        col_17 = (mix(haze, night, (1.0 - exp((-(h_3) * 4.6)))) + (((dusk * dome) * dome) * 0.35));
        float _e87 = clouds(vec2(((p_25.x * 1.1) + (m_31.time * 0.006)), ((h_3 * 6.5) + 2.0)));
        vec3 _e88 = col_17;
        col_17 = (_e88 + (((haze * smoothstep(0.45, 0.8, _e87)) * exp((-(h_3) * 3.2))) * 0.75));
        vec3 _e101 = col_17;
        col_17 = mix(_e101, night, (smoothstep(0.5, 0.8, (1.0 - _e87)) * 0.35));
        vec2 g_11 = (vec2(p_25.x, h_3) * 70.0);
        vec3 _e114 = col_17;
        float _e115 = star(g_11);
        col_17 = (_e114 + vec3(((_e115 * smoothstep(0.12, 0.45, h_3)) * 0.5)));
        if ((h_3 < 0.14)) {
            float _e133 = noise(vec2(((p_25.x * 2.3) + 5.0), 1.0));
            float _e143 = noise(vec2((p_25.x * 8.0), 4.0));
            float _e152 = noise(vec2((p_25.x * 31.0), 9.0));
            float far_6 = (((0.036 + (0.075 * _e133)) + (0.02 * _e143)) + (0.006 * _e152));
            float _e163 = noise(vec2(((p_25.x * 3.1) + 21.0), 7.0));
            float _e181 = noise(vec2((p_25.x * 46.0), 2.0));
            float near_5 = ((0.012 + ((0.042 * _e163) * smoothstep(0.0, 0.5, abs((p_25.x - 0.3))))) + (0.007 * _e181));
            vec3 _e185 = col_17;
            float _e196 = px;
            float _e198 = px;
            col_17 = mix(_e185, mix((haze * 0.55), (night * 0.9), (smoothstep(0.0, far_6, h_3) * 0.8)), smoothstep(_e196, -(_e198), (h_3 - far_6)));
            vec3 _e203 = col_17;
            float _e212 = px;
            float _e214 = px;
            col_17 = mix(_e203, mix((haze * 0.24), (night * 0.5), smoothstep(0.0, near_5, h_3)), smoothstep(_e212, -(_e214), (h_3 - near_5)));
        }
    } else {
        float z_2 = (1.0 / max(p_25.y, 0.0001));
        float _e226 = road_bend(p_25.y);
        float side_4 = ((p_25.x - _e226) * z_2);
        float _e230 = px;
        float step_z = ((_e230 * z_2) * z_2);
        float along_2 = (z_2 + way_2);
        float _e240 = sq((side_4 * 0.3));
        float beam = ((exp((-(z_2) * 0.085)) * exp(-(_e240))) * 1.5);
        float _e247 = px;
        float fine_2 = clamp((1.0 - ((_e247 * z_2) * 60.0)), 0.0, 1.0);
        float _e261 = noise(vec2((side_4 * 70.0), (along_2 * 1.7)));
        float _e271 = noise(vec2((side_4 * 31.0), ((along_2 * 0.9) + 7.0)));
        float rough = mix(0.5, ((_e261 * 0.6) + (_e271 * 0.4)), fine_2);
        float _e282 = noise(vec2((side_4 * 2.4), (along_2 * 0.12)));
        float worn = (0.7 + (0.6 * _e282));
        float on = max(smoothstep(2.95, 2.8, abs(side_4)), smoothstep(2.45, 2.3, abs((side_4 + 6.1))));
        col_17 = mix((night * 0.32), ((((vec3(0.036, 0.037, 0.042) * beam) + (night * 0.45)) * (0.7 + (0.6 * rough))) * worn), on);
        float lit_6 = ((0.1 + (0.95 * beam)) * (0.82 + (0.3 * rough)));
        float _e337 = px;
        float edge_4 = clamp(((((0.04 - min(abs((abs(side_4) - 2.5)), abs((side_4 + 8.1)))) * p_25.y) / _e337) + 0.5), 0.0, 1.0);
        float phase = fract((along_2 / 6.0));
        float soft_3 = clamp(((step_z / 6.0) + 0.02), 0.0, 0.5);
        float dash = mix((smoothstep(0.0, soft_3, phase) * smoothstep((0.34 + soft_3), 0.34, phase)), 0.33, smoothstep(0.2, 0.5, soft_3));
        float _e375 = px;
        float lane = (clamp(((((0.04 - abs((abs(side_4) - 0.833))) * p_25.y) / _e375) + 0.5), 0.0, 1.0) * dash);
        float _e387 = px;
        float thin = min(((0.1 * p_25.y) / _e387), 1.0);
        vec3 _e391 = col_17;
        col_17 = (_e391 + ((((vec3(0.86, 0.87, 0.9) * max(edge_4, lane)) * lit_6) * thin) * 0.3));
        float _e408 = noise(vec2((side_4 * 1.3), (along_2 * 0.3)));
        float wet = ((0.45 + (0.75 * _e408)) * on);
        vec3 _e414 = col_17;
        col_17 = (_e414 + ((((haze * exp((-(p_25.y) * 9.0))) * 0.55) * wet) + ((haze * exp((-(p_25.y) * 38.0))) * 0.5)));
        float _e440 = road_bend((p_25.y / 0.6));
        float _e444 = road_bend((p_25.y / 0.48000002));
        vec2 bends = vec2(_e440, _e444);
        float _e449 = road_bend((p_25.y / 1.45));
        vec4 reach = max(vec4(smoothstep(0.03, 0.02, p_25.y)), smoothstep(vec4(-1.6, -10.0, 0.6, -7.0), vec4(-3.6, -6.5, -1.8, -4.0), vec4(side_4)));
        bool loop_init_17 = true;
        while(true) {
            if (!loop_init_17) {
                int _e645 = i_17;
                i_17 = (_e645 + 1);
            }
            loop_init_17 = false;
            int _e470 = i_17;
            if ((_e470 < 14)) {
            } else {
                break;
            }
            {
                int _e473 = i_17;
                float n_19 = float(_e473);
                int _e475 = i_17;
                bool ours = (_e475 < 7);
                float up_here = (ours ? reach.y : reach.x);
                float down_here = (ours ? reach.w : reach.z);
                float k_6 = fract(((n_19 * 0.618) + 0.13));
                int _e495 = i_17;
                int _e501 = i_17;
                int _e504 = i_17;
                int _e505 = i_17;
                float sides = ((ours ? (((_e495 < 3) ? -1.95 : 1.3) + (0.24 * float(((_e505 < 3) ? _e504 : (_e501 - 3))))) : (-4.55 - (0.42 * (n_19 - 7.0)))) + (0.12 * k_6));
                t = vec2(0.0);
                below = vec2(0.0);
                if ((up_here > 0.0)) {
                    int _e525 = i_17;
                    int _e529 = i_17;
                    vec2 _e537 = trail(p_25, sides, vec2(0.4, 0.52)[(_e525 % 2)], bends[(_e529 % 2)], (0.013 + (0.012 * k_6)));
                    t = (_e537 * up_here);
                }
                if ((down_here > 0.0)) {
                    vec2 _e543 = trail(p_25, sides, -0.45, _e449, 0.07);
                    below = (_e543 * down_here);
                }
                float _e546 = t.x;
                float _e548 = t.y;
                float _e553 = below.x;
                float _e555 = below.y;
                if ((((_e546 + (_e548 * 0.1)) + ((_e553 + (_e555 * 0.2)) * 0.1)) < 0.003)) {
                    continue;
                }
                float _e578 = noise(vec2((((z_2 * 0.07) + (m_31.time * (ours ? -0.6 : 1.1))) + (k_6 * 40.0)), (n_19 * 3.0)));
                float flow = (0.25 + (1.0 * _e578));
                vec3 tint_17 = mix((ours ? vec3(1.0, 0.07, 0.035) : vec3(1.0, 0.84, 0.64)), (ours ? vec3(1.0, 0.2, 0.05) : vec3(0.86, 0.92, 1.0)), step(0.6, k_6));
                float near_6 = smoothstep(1.2, 3.5, z_2);
                vec3 _e607 = col_17;
                float _e609 = t.x;
                float _e617 = t.y;
                col_17 = (_e607 + (((tint_17 * (((_e609 * 1.9) * mix(0.45, 1.0, near_6)) + (_e617 * 0.13))) * flow) * (0.8 + (0.4 * m_31.bass))));
                vec3 _e630 = col_17;
                float _e632 = below.x;
                float _e636 = below.y;
                col_17 = (_e630 + (((tint_17 * ((_e632 * 0.1) + (_e636 * 0.02))) * flow) * wet));
            }
        }
    }
    bool loop_init_18 = true;
    while(true) {
        if (!loop_init_18) {
            int _e934 = i_18;
            i_18 = (_e934 + 1);
        }
        loop_init_18 = false;
        int _e649 = i_18;
        if ((_e649 < 9)) {
        } else {
            break;
        }
        {
            int _e652 = i_18;
            float z_3 = ((((float(_e652) + 1.0) - fract((way_2 / 16.0))) * 16.0) - 11.0);
            if ((z_3 < 0.6)) {
                continue;
            }
            int _e666 = i_18;
            if ((_e666 > 2)) {
                if (!((p_25.x < -0.1))) {
                    local_2 = (p_25.x > 0.6);
                } else {
                    local_2 = true;
                }
                bool _e681 = local_2;
                if (!(_e681)) {
                    local_3 = (abs(p_25.y) > 0.34);
                } else {
                    local_3 = true;
                }
                bool _e690 = local_3;
                local_1 = _e690;
            } else {
                local_1 = false;
            }
            bool _e692 = local_1;
            if (_e692) {
                break;
            }
            float down_2 = (1.0 / z_3);
            float _e695 = road_bend(down_2);
            float there_1 = (smoothstep(150.0, 60.0, z_3) * smoothstep(0.6, 2.5, z_3));
            k = -1.0;
            bool loop_init_19 = true;
            while(true) {
                if (!loop_init_19) {
                    float _e930 = k;
                    k = (_e930 + 2.0);
                }
                loop_init_19 = false;
                float _e705 = k;
                if ((_e705 < 2.0)) {
                } else {
                    break;
                }
                {
                    float _e708 = k;
                    vec2 at_13 = vec2((_e695 + ((_e708 * 2.75) * down_2)), (-3.3 * down_2));
                    float _e716 = k;
                    float foot = (_e695 + ((_e716 * 3.4) * down_2));
                    if (!((abs((p_25.x - at_13.x)) > ((5.0 * down_2) + 0.22)))) {
                        local_4 = (p_25.y < ((at_13.y - (1.6 * down_2)) - 0.22));
                    } else {
                        local_4 = true;
                    }
                    bool _e742 = local_4;
                    if (!(_e742)) {
                        local_5 = (p_25.y > ((8.0 * down_2) + 0.1));
                    } else {
                        local_5 = true;
                    }
                    bool _e753 = local_5;
                    if (_e753) {
                        continue;
                    }
                    float _e761 = px;
                    float mast = ((clamp(((((0.026 * down_2) - abs((p_25.x - foot))) / _e761) + 0.5), 0.0, 1.0) * step((at_13.y - (0.02 * down_2)), p_25.y)) * step(p_25.y, down_2));
                    float _e789 = px;
                    float arm_1 = ((clamp(((((0.018 * down_2) - abs(((p_25.y - at_13.y) + (0.02 * down_2)))) / _e789) + 0.5), 0.0, 1.0) * step(min(at_13.x, foot), p_25.x)) * step(p_25.x, max(at_13.x, foot)));
                    vec3 _e806 = col_17;
                    col_17 = mix(_e806, (vec3(0.016, 0.017, 0.022) + (haze * 0.12)), ((max(mast, arm_1) * there_1) * 0.92));
                    float r_18 = length(((p_25 - at_13) * vec2(0.55, 1.0)));
                    if ((r_18 < ((1.4 * down_2) + 0.2))) {
                        vec3 _e830 = col_17;
                        float _e835 = px;
                        float _e838 = sq((r_18 / ((0.085 * down_2) + _e835)));
                        col_17 = (_e830 + ((amber * there_1) * (((exp(-(_e838)) * 2.6) + (exp((-(r_18) / ((0.35 * down_2) + 0.004))) * 0.42)) + ((exp((-(r_18) / 0.07)) * 0.045) * min((down_2 * 8.0), 1.0)))));
                    }
                    if ((p_25.y > 0.0)) {
                        vec2 pool = ((p_25 - vec2(at_13.x, down_2)) / vec2((2.6 * down_2), (0.55 * down_2)));
                        vec3 _e879 = col_17;
                        col_17 = (_e879 + (((amber * there_1) * exp(-(dot(pool, pool)))) * 0.05));
                        vec2 run_1 = vec2(((p_25.x - at_13.x) / ((0.12 * down_2) + 0.002)), ((p_25.y - (3.4 * down_2)) / (2.1 * down_2)));
                        if ((dot(run_1, run_1) < 6.0)) {
                            vec3 _e907 = col_17;
                            float _e925 = noise(vec2((p_25.x * 90.0), (((1.0 / p_25.y) + way_2) * 1.3)));
                            col_17 = (_e907 + ((((amber * there_1) * exp(-(dot(run_1, run_1)))) * 0.16) * (0.5 + _e925)));
                        }
                    }
                }
            }
        }
    }
    vec3 _e936 = col_17;
    col_17 = (_e936 * (1.0 - (0.32 * dot(vec2((p_25.x * 0.8), (uv_12.y - 0.5)), vec2((p_25.x * 0.8), (uv_12.y - 0.5))))));
    vec3 _e957 = col_17;
    vec3 _e960 = film((_e957 * 1.15));
    float _e969 = hash((pixel + vec2((floor((m_31.time * 24.0)) * 7.0))));
    return (_e960 + vec3(((_e969 - 0.5) * 0.016)));
}

vec3 town(vec2 p_9, float soft, Music m_32) {
    vec3 col_18 = vec3(0.0);
    int i_19 = 0;
    vec3 tint_1 = vec3(0.0);
    float _e8 = sq(((p_9.y - 0.16) * 2.4));
    float band_1 = exp(-(_e8));
    col_18 = mix((vec3(0.006, 0.01, 0.02) + (m_32.b * 0.03)), ((m_32.a * 0.09) + (m_32.b * 0.06)), band_1);
    bool loop_init_20 = true;
    while(true) {
        if (!loop_init_20) {
            int _e194 = i_19;
            i_19 = (_e194 + 1);
        }
        loop_init_20 = false;
        int _e30 = i_19;
        if ((_e30 < 4)) {
        } else {
            break;
        }
        {
            int _e33 = i_19;
            float n_20 = float(_e33);
            float many_1 = (2.3 + (1.9 * n_20));
            float turn_3 = (0.4 + (n_20 * 1.1));
            vec2 g_12 = (((mat2x2(vec2(cos(turn_3), sin(turn_3)), vec2(-(sin(turn_3)), cos(turn_3))) * p_9) * many_1) + vec2(((n_20 * 7.3) + ((m_32.time * 0.005) * (n_20 + 1.0))), (n_20 * 3.9)));
            vec2 cell_2 = floor(g_12);
            float _e71 = hash((cell_2 + vec2((n_20 * 19.0))));
            if ((_e71 < 0.5)) {
                continue;
            }
            float _e77 = hash((cell_2 + vec2(41.0)));
            float r_19 = (0.15 + (0.16 * _e77));
            float _e89 = hash((cell_2 + vec2(5.0)));
            float _e93 = hash((cell_2 + vec2(77.0)));
            vec2 c_8 = (vec2(r_19) + ((1.0 - (2.0 * r_19)) * vec2(_e89, _e93)));
            float d_19 = length((fract(g_12) - c_8));
            if ((d_19 > r_19)) {
                continue;
            }
            float spot = (smoothstep(r_19, (r_19 * (0.9 - (0.75 * soft))), d_19) * (0.7 + (0.45 * smoothstep((r_19 * 0.5), (r_19 * 0.93), d_19))));
            float kind_1 = fract((_e71 * 23.0));
            tint_1 = mix(vec3(1.0, 0.62, 0.28), vec3(1.0, 0.86, 0.68), fract((_e71 * 57.0)));
            if ((kind_1 > 0.86)) {
                tint_1 = vec3(1.0, 0.13, 0.08);
            }
            if ((kind_1 < 0.42)) {
                tint_1 = (mix(m_32.a, m_32.b, fract((_e71 * 91.0))) * 1.2);
            }
            float blink_1 = ((0.82 + (0.18 * sin(((m_32.time * (0.3 + _e71)) + (_e71 * 60.0))))) + (0.16 * m_32.bass));
            vec3 _e166 = col_18;
            vec3 _e167 = tint_1;
            float _e175 = sq(((p_9.y - 0.13) * 3.3));
            col_18 = (_e166 + (((((_e167 * spot) * blink_1) * exp(-(_e175))) * (0.35 + (0.65 * fract((_e71 * 131.0))))) * (0.95 - (0.13 * n_20))));
        }
    }
    vec3 _e196 = col_18;
    return _e196;
}

vec4 water(vec2 p_10, float t_1) {
    vec4 out_ = vec4(0.0);
    int i_20 = 0;
    int i_21 = 0;
    float _e10 = noise(((p_10 * 3.1) + vec2(40.0)));
    float some = (smoothstep(0.35, 0.75, _e10) * 0.44);
    bool loop_init_21 = true;
    while(true) {
        if (!loop_init_21) {
            int _e121 = i_20;
            i_20 = (_e121 + 1);
        }
        loop_init_21 = false;
        int _e18 = i_20;
        if ((_e18 < 3)) {
        } else {
            break;
        }
        {
            int _e21 = i_20;
            float n_21 = float(_e21);
            float turn_4 = (0.5 + (n_21 * 0.9));
            mat2x2 rot = mat2x2(vec2(cos(turn_4), sin(turn_4)), vec2(-(sin(turn_4)), cos(turn_4)));
            vec2 g_13 = (((rot * p_10) * (11.0 + (13.0 * n_21))) + vec2((n_21 * 31.7)));
            vec2 cell_3 = floor(g_13);
            float _e46 = hash(cell_3);
            if ((_e46 < (0.92 - some))) {
                continue;
            }
            float age = fract(((t_1 * 0.018) + (_e46 * 7.0)));
            float _e59 = hash((cell_3 + vec2(9.0)));
            float _e60 = sq(_e59);
            float _e61 = sq(_e60);
            float r_20 = (((0.07 + (0.25 * _e61)) * smoothstep(0.0, 0.02, age)) * smoothstep(1.0, 0.7, age));
            float _e83 = hash((cell_3 + vec2(3.0)));
            float _e87 = hash((cell_3 + vec2(13.0)));
            vec2 c_9 = (vec2((1.15 * r_20)) + ((1.0 - (2.3 * r_20)) * vec2(_e83, _e87)));
            vec2 d_20 = (((transpose(rot) * (fract(g_13) - c_9)) * vec2(1.0, 0.88)) / vec2(max(r_20, 0.001)));
            float there_2 = (smoothstep(1.0, 0.86, length(d_20)) * step(0.02, r_20));
            vec4 _e111 = out_;
            float _e115 = out_.z;
            float _e118 = out_.w;
            out_ = vec4(mix(_e111.xy, d_20, there_2), max(_e115, there_2), _e118);
        }
    }
    bool loop_init_22 = true;
    while(true) {
        if (!loop_init_22) {
            int _e304 = i_21;
            i_21 = (_e304 + 1);
        }
        loop_init_22 = false;
        int _e125 = i_21;
        if ((_e125 < 3)) {
        } else {
            break;
        }
        {
            int _e128 = i_21;
            float n_22 = float(_e128);
            float many_2 = (3.1 + (2.3 * n_22));
            float column = floor(((p_10.x * many_2) + (n_22 * 0.37)));
            float _e143 = hash(vec2(column, (50.0 + n_22)));
            float clock = ((t_1 * (0.035 + (0.03 * _e143))) + (_e143 * 9.0));
            float k_7 = fract(clock);
            float _e160 = hash(vec2((column + (floor(clock) * 13.0)), (90.0 + n_22)));
            float r_21 = (0.009 + (0.01 * _e160));
            float y_6 = (-0.62 + (1.35 * (k_7 + (0.05 * sin(((k_7 * 25.0) + (_e143 * 6.0)))))));
            float sway_1 = ((0.006 * sin(((p_10.y * 17.0) + (_e160 * 30.0)))) + (0.0035 * sin(((p_10.y * 41.0) + (_e160 * 9.0)))));
            float mid = (((((column + 0.3) + (0.4 * _e160)) - (n_22 * 0.37)) / many_2) + sway_1);
            vec2 d_21 = (vec2((p_10.x - mid), ((p_10.y - y_6) * ((p_10.y > y_6) ? 1.0 : 0.72))) / vec2(r_21));
            if ((abs(d_21.x) > 1.05)) {
                continue;
            }
            float there_3 = smoothstep(1.0, 0.88, length(d_21));
            float past = (y_6 - p_10.y);
            float wipe = ((smoothstep(0.75, 0.45, abs(d_21.x)) * step(0.0, past)) * smoothstep(0.55, 0.0, past));
            vec2 bead = (vec2(d_21.x, ((fract(((p_10.y * 34.0) + (_e160 * 5.0))) - 0.5) * 2.4)) / vec2(0.42));
            float _e280 = hash(vec2(floor(((p_10.y * 34.0) + (_e160 * 5.0))), (column + (n_22 * 5.0))));
            float left_3 = (((smoothstep(1.0, 0.8, length(bead)) * step(0.02, past)) * smoothstep(0.42, 0.05, past)) * step(0.4, _e280));
            vec4 _e284 = out_;
            float _e288 = out_.z;
            float _e291 = out_.w;
            out_ = vec4(mix(_e284.xy, bead, left_3), max(_e288, left_3), max(_e291, wipe));
            vec4 _e294 = out_;
            float _e298 = out_.z;
            float _e301 = out_.w;
            out_ = vec4(mix(_e294.xy, d_21, there_3), max(_e298, there_3), _e301);
        }
    }
    vec4 _e306 = out_;
    return _e306;
}

vec3 pane(vec2 uv_13, float x_12, vec2 pixel_1, Music m_33) {
    vec3 col_19 = vec3(0.0);
    vec3 drop = vec3(0.0);
    vec2 p_26 = vec2(x_12, (uv_13.y - 0.5));
    vec4 _e9 = water(p_26, m_33.time);
    vec3 _e11 = town(p_26, 1.0, m_33);
    float _e23 = mist((p_26 * 3.0));
    vec3 dim = ((_e11 * 0.8) + (((m_33.a * 0.018) + (m_33.b * 0.015)) * (0.7 + (0.6 * _e23))));
    col_19 = dim;
    if ((_e9.w > 0.004)) {
        vec3 _e35 = town(p_26, 0.3, m_33);
        col_19 = mix(dim, _e35, (_e9.w * 0.85));
    }
    if ((_e9.z > 0.0)) {
        float r_22 = min(length(_e9.xy), 1.0);
        vec3 _e59 = town(vec2((p_26.x - (_e9.x * 0.28)), (0.13 - (_e9.y * 0.26))), 0.5, m_33);
        float rim_1 = smoothstep(0.62, 1.0, r_22);
        drop = ((_e59 * (1.0 - (0.8 * rim_1))) + ((((m_33.a * 0.1) + vec3(0.015)) * smoothstep(-0.2, 0.95, _e9.y)) * (1.0 - rim_1)));
        vec2 glint = (_e9.xy - vec2(-0.36, -0.42));
        vec3 _e89 = drop;
        drop = (_e89 + ((vec3(1.0, 0.97, 0.92) * exp((-(dot(glint, glint)) * 42.0))) * 0.4));
        vec3 _e103 = col_19;
        vec3 _e104 = drop;
        col_19 = mix(_e103, _e104, _e9.z);
    }
    vec3 _e107 = col_19;
    col_19 = (_e107 * (1.0 - (0.5 * dot((p_26 * vec2(0.75, 1.0)), (p_26 * vec2(0.75, 1.0))))));
    vec3 _e122 = col_19;
    vec3 _e125 = film((_e122 * 1.2));
    float _e134 = hash((pixel_1 + vec2((floor((m_33.time * 24.0)) * 7.0))));
    return (_e125 + vec3(((_e134 - 0.5) * 0.014)));
}

vec3 heaven(vec2 q_18, float h_2, float rise, Music m_34) {
    vec3 col_20 = vec3(0.0);
    float day = smoothstep(0.02, 0.36, rise);
    float _e11 = sq(((rise - 0.02) * 6.5));
    float low_1 = exp(-(_e11));
    vec3 zenith = mix(mix(vec3(0.012, 0.018, 0.05), vec3(0.1, 0.12, 0.29), smoothstep(-0.1, 0.05, rise)), vec3(0.075, 0.22, 0.5), day);
    vec3 rim_2 = mix(mix(vec3(0.05, 0.06, 0.14), vec3(0.93, 0.42, 0.22), smoothstep(-0.1, 0.03, rise)), vec3(0.5, 0.66, 0.8), day);
    float r_23 = length(q_18);
    col_20 = mix(rim_2, zenith, (1.0 - exp((-(max(h_2, 0.0)) * mix(4.2, 2.6, day)))));
    vec3 _e61 = col_20;
    float _e71 = sq(((h_2 - 0.2) * 5.5));
    col_20 = (_e61 + (((vec3(0.35, 0.1, 0.26) * low_1) * exp(-(_e71))) * 0.5));
    vec3 _e78 = col_20;
    col_20 = (_e78 + ((mix(vec3(1.0, 0.45, 0.16), vec3(1.0, 0.92, 0.78), day) * ((exp((-(r_23) * 5.5)) * 0.55) + (exp((-(r_23) * 1.9)) * 0.16))) * smoothstep(-0.14, 0.0, rise)));
    vec3 _e107 = col_20;
    vec3 _e108 = col_20;
    return mix(_e107, (_e108 * (vec3(0.55) + (m_34.a * 0.9))), 0.22);
}

vec3 sky(vec2 uv_14, vec2 q_19, float x_13, vec2 center, vec2 pixel_2, Music m_35) {
    vec3 col_21 = vec3(0.0);
    float rise_1 = (SHORE - center.y);
    float day_1 = smoothstep(0.02, 0.36, rise_1);
    float h_4 = (SHORE - uv_14.y);
    vec3 warm = mix(vec3(1.0, 0.5, 0.24), vec3(1.0, 0.97, 0.9), smoothstep(0.0, 0.3, rise_1));
    if ((h_4 > 0.0)) {
        vec3 _e32 = heaven(q_19, h_4, rise_1, m_35);
        col_21 = _e32;
        vec2 g_14 = (vec2(x_13, h_4) * 62.0);
        vec3 _e36 = col_21;
        float _e37 = star(g_14);
        col_21 = (_e36 + vec3((((_e37 * smoothstep(0.03, -0.09, rise_1)) * smoothstep(0.05, 0.4, h_4)) * 0.8)));
        float r_24 = length(q_19);
        vec2 c_10 = (vec2(x_13, 1.0) / vec2((h_4 + 0.16)));
        vec2 drift = vec2((m_35.time * 0.012), 0.0);
        float _e70 = clouds((((c_10 * vec2(0.8, 1.15)) + drift) + vec2(4.0)));
        float _e78 = noise(((c_10 * vec2(17.0, 23.0)) + (drift * 9.0)));
        float f_1 = (_e70 + ((_e78 - 0.5) * 0.045));
        float body_2 = (smoothstep(0.5, 0.76, f_1) * smoothstep(0.0, 0.1, h_4));
        vec2 to_3 = (normalize((vec2(-(q_19.x), q_19.y) + vec2(0.0001))) * 0.13);
        float _e110 = clouds(((((c_10 + to_3) * vec2(0.8, 1.15)) + drift) + vec2(4.0)));
        float lit_7 = clamp((((f_1 - _e110) * 4.5) + 0.55), 0.0, 1.0);
        vec3 _e121 = heaven(q_19, (h_4 * 0.6), rise_1, m_35);
        vec3 shade = mix((_e121 * 0.62), mix(vec3(1.05, 0.52, 0.42), vec3(0.96, 0.96, 0.95), day_1), (lit_7 * smoothstep(-0.1, 0.04, rise_1)));
        vec3 _e138 = col_21;
        col_21 = mix(_e138, shade, (body_2 * 0.72));
        vec3 bright = mix(vec3(1.0, 0.62, 0.3), vec3(1.0, 0.95, 0.84), day_1);
        vec3 _e151 = col_21;
        float _e153 = px;
        float _e157 = px;
        col_21 = (_e151 + ((bright * ((smoothstep((0.034 + _e153), (0.034 - _e157), r_24) * 2.4) + ((exp((-(r_24) * 13.0)) * 0.55) * day_1))) * (1.0 - (0.55 * body_2))));
    } else {
        float d_22 = -(h_4);
        float z_4 = (0.1 / (d_22 + 0.004));
        vec2 w_5 = vec2(((x_13 * z_4) * 3.0), (z_4 * 7.5));
        float _e190 = px;
        float calm = clamp((1.0 - (((_e190 * z_4) * z_4) * 40.0)), 0.0, 1.0);
        float _e208 = noise((w_5 + vec2((m_35.time * 0.25), (m_35.time * 0.6))));
        float _e224 = noise(((w_5 * vec2(2.2, 2.7)) - vec2((m_35.time * 0.4), (-(m_35.time) * 0.5))));
        float _e244 = noise(((w_5 * vec2(6.1, 5.3)) + vec2((m_35.time * 0.7), (-(m_35.time) * 0.9))));
        float _e250 = px;
        float swell_1 = (((((_e208 * 0.6) + (_e224 * 0.4)) - 0.5) * calm) + (((_e244 - 0.5) * 0.22) * clamp((1.0 - (((_e250 * z_4) * z_4) * 170.0)), 0.0, 1.0)));
        float up_2 = max(((d_22 * 0.85) + (swell_1 * 0.16)), 0.0);
        vec3 _e278 = heaven(vec2((q_19.x + (swell_1 * 0.12)), ((SHORE - up_2) - center.y)), up_2, rise_1, m_35);
        vec3 deep_3 = mix(vec3(0.006, 0.014, 0.035), vec3(0.015, 0.075, 0.14), day_1);
        col_21 = mix(deep_3, _e278, clamp(((0.72 * exp((-(d_22) * 2.4))) + (swell_1 * 0.55)), 0.08, 0.95));
        float _e307 = sq((q_19.x / (0.05 + (d_22 * 0.42))));
        float path_1 = exp(-(_e307));
        float glint_1 = ((smoothstep(0.13, 0.36, swell_1) * calm) + ((1.0 - calm) * 0.32));
        vec3 _e319 = col_21;
        col_21 = (_e319 + (((((warm * glint_1) * path_1) * exp((-(d_22) * 1.2))) * smoothstep(-0.05, 0.05, rise_1)) * (1.0 + (0.35 * m_35.high))));
        vec3 _e339 = heaven(q_19, 0.0, rise_1, m_35);
        vec3 _e340 = col_21;
        col_21 = mix(_e339, _e340, smoothstep(0.0, 0.03, d_22));
    }
    vec3 _e345 = col_21;
    col_21 = (_e345 * (1.0 - (0.22 * dot(vec2((x_13 * 0.7), (uv_14.y - 0.5)), vec2((x_13 * 0.7), (uv_14.y - 0.5))))));
    vec3 _e364 = col_21;
    vec3 _e369 = film((_e364 * mix(0.82, 1.0, day_1)));
    float _e378 = hash((pixel_2 + vec2((floor((m_35.time * 24.0)) * 7.0))));
    return (_e369 + vec3(((_e378 - 0.5) * 0.012)));
}

float rocks(float x_14) {
    float sum_1 = 0.0;
    float by = 0.5;
    float at = 0.0;
    int i_22 = 0;
    at = x_14;
    bool loop_init_23 = true;
    while(true) {
        if (!loop_init_23) {
            int _e40 = i_22;
            i_22 = (_e40 + 1);
        }
        loop_init_23 = false;
        int _e8 = i_22;
        if ((_e8 < 6)) {
        } else {
            break;
        }
        {
            float _e11 = at;
            int _e12 = i_22;
            float _e19 = noise(vec2(_e11, ((float(_e12) * 7.0) + 0.5)));
            float _e20 = sum_1;
            float _e21 = by;
            sum_1 = (_e20 + (_e21 * (1.0 - abs(((_e19 * 2.0) - 1.0)))));
            float _e31 = by;
            by = (_e31 * 0.46);
            float _e34 = at;
            at = ((_e34 * 2.13) + 3.7);
        }
    }
    float _e42 = sum_1;
    return _e42;
}

float forest(float x_15, float y, float tall_1, float seed) {
    bool local_6 = false;
    float there = 0.0;
    int i_23 = -1;
    if (!((y > tall_1))) {
        float _e9 = px;
        local_6 = (y < (-4.0 * _e9));
    } else {
        local_6 = true;
    }
    bool _e14 = local_6;
    if (_e14) {
        return 0.0;
    }
    float g_15 = (x_15 / (tall_1 * 0.3));
    bool loop_init_24 = true;
    while(true) {
        if (!loop_init_24) {
            int _e123 = i_23;
            i_23 = (_e123 + 1);
        }
        loop_init_24 = false;
        int _e23 = i_23;
        if ((_e23 < 3)) {
        } else {
            break;
        }
        {
            int _e27 = i_23;
            float cell_4 = (floor(g_15) + float(_e27));
            float _e31 = hash(vec2(cell_4, seed));
            float high_1 = (tall_1 * (0.42 + (0.58 * _e31)));
            float up_3 = (y / high_1);
            if ((up_3 > 1.0)) {
                continue;
            }
            float _e44 = hash(vec2(cell_4, (seed + 5.0)));
            float off_2 = ((((g_15 - cell_4) - (0.9 * _e44)) * tall_1) * 0.3);
            float _e58 = px;
            if ((abs(off_2) > ((((1.0 - up_3) * high_1) * 0.24) + _e58))) {
                continue;
            }
            float tier = (((1.0 - up_3) * (9.0 + (5.0 * _e31))) + ((off_2 > 0.0) ? 0.37 : 0.0));
            float bough = ((fract(tier) * 0.5) + 0.5);
            float _e90 = noise(vec2((up_3 * 90.0), ((cell_4 * 3.0) + ((off_2 > 0.0) ? 9.0 : 0.0))));
            float ragged = (0.78 + (0.44 * _e90));
            float half_1 = max((((((1.0 - up_3) * high_1) * 0.19) * bough) * ragged), (((1.0 - up_3) * high_1) * 0.012));
            float _e108 = there;
            float _e112 = px;
            there = max(_e108, clamp((((half_1 - abs(off_2)) / (_e112 * 1.3)) + 0.5), 0.0, 1.0));
        }
    }
    float _e125 = there;
    return _e125;
}

vec3 peaks(vec2 uv_15, float x_16, vec2 pixel_3, Music m_36) {
    vec3 col_22 = vec3(0.0);
    float left = 0.0;
    int i_24 = 5;
    bool local_7 = false;
    vec3 rock = vec3(0.0);
    bool local_8 = false;
    vec3 sky_1 = vec3(0.0);
    float h_5 = (1.0 - uv_15.y);
    vec3 glow_1 = mix(m_36.a, vec3(1.0, 0.72, 0.52), 0.45);
    vec3 air = mix(m_36.b, vec3(0.42, 0.52, 0.72), 0.55);
    float _e27 = noise(vec2(((x_16 * 1.3) + 40.0), 2.0));
    float _e34 = sq((x_16 * 0.7));
    float ground = ((0.015 + (0.09 * _e27)) + (0.13 * _e34));
    float _e43 = forest((x_16 + 8.0), (h_5 - ground), 0.15, 3.0);
    float _e45 = px;
    float _e47 = px;
    float wood_1 = max(_e43, smoothstep(_e45, -(_e47), ((h_5 - ground) - 0.012)));
    col_22 = (((air * 0.008) + vec3(0.002, 0.003, 0.005)) * wood_1);
    left = (1.0 - wood_1);
    bool loop_init_25 = true;
    while(true) {
        if (!loop_init_25) {
            int _e245 = i_24;
            i_24 = (_e245 - 1);
        }
        loop_init_25 = false;
        int _e68 = i_24;
        if ((_e68 >= 0)) {
            float _e73 = left;
            local_7 = (_e73 > 0.004);
        } else {
            local_7 = false;
        }
        bool _e77 = local_7;
        if (_e77) {
        } else {
            break;
        }
        {
            int _e78 = i_24;
            float n_23 = float(_e78);
            float near_7 = (n_23 / 5.0);
            float base = mix(0.3, 0.0, pow(near_7, 0.75));
            float tall_3 = mix(0.44, 0.24, pow(near_7, 0.6));
            if ((h_5 > (base + tall_3))) {
                continue;
            }
            float way_3 = ((((x_16 * (1.25 + (0.3 * n_23))) + (n_23 * 17.3)) + 2.4) + ((m_36.time * 0.0022) * (1.0 + (n_23 * 1.3))));
            float _e113 = rocks(way_3);
            float down_3 = ((base + (pow(_e113, 1.35) * tall_3)) - h_5);
            float _e120 = px;
            float in_ = clamp(((down_3 / _e120) + 0.5), 0.0, 1.0);
            if ((in_ <= 0.0)) {
                continue;
            }
            rock = mix((mix(glow_1, air, 0.55) * 0.36), ((air * 0.022) + vec3(0.003, 0.005, 0.009)), pow(near_7, 0.62));
            vec3 fog = (mix(glow_1, air, (0.2 + (0.5 * near_7))) * mix(0.5, 0.15, near_7));
            float _e175 = noise(vec2(((x_16 * (1.6 + (n_23 * 0.5))) - ((m_36.time * 0.02) * (1.0 + near_7))), (((h_5 * 5.0) + (n_23 * 3.0)) + (m_36.time * 0.008))));
            float deep_4 = smoothstep(0.03, mix(0.3, 0.17, near_7), (((base + mix(0.17, 0.1, near_7)) - h_5) + ((_e175 - 0.5) * 0.15)));
            if ((down_3 < 0.12)) {
                int _e195 = i_24;
                local_8 = (_e195 < 4);
            } else {
                local_8 = false;
            }
            bool _e199 = local_8;
            if (_e199) {
                float _e202 = rocks((way_3 + 0.02));
                float _e205 = rocks((way_3 - 0.02));
                float side_5 = clamp(((_e202 - _e205) * -2.2), 0.0, 1.0);
                vec3 _e212 = rock;
                rock = (_e212 + (((((glow_1 * side_5) * exp((-(down_3) * 17.0))) * smoothstep(0.12, 0.08, down_3)) * (1.0 - near_7)) * 0.16));
            }
            vec3 _e229 = col_22;
            vec3 _e230 = rock;
            float _e237 = left;
            col_22 = (_e229 + ((mix(_e230, fog, (deep_4 * mix(1.0, 0.72, near_7))) * in_) * _e237));
            float _e240 = left;
            left = (_e240 * (1.0 - in_));
        }
    }
    float _e247 = left;
    if ((_e247 > 0.004)) {
        vec2 sun_1 = vec2((x_16 + 0.36), (h_5 - 0.56));
        sky_1 = mix((glow_1 * 0.52), (air * 0.13), smoothstep(0.4, 0.98, (h_5 + (0.1 * x_16))));
        vec3 _e267 = sky_1;
        sky_1 = (_e267 + (glow_1 * (exp((-(length((sun_1 * vec2(0.8, 1.3)))) * 3.6)) * 0.62)));
        vec3 _e281 = sky_1;
        float _e291 = clouds(vec2(((x_16 * 0.9) + (m_36.time * 0.004)), (h_5 * 7.0)));
        sky_1 = (_e281 + (((glow_1 * smoothstep(0.52, 0.85, _e291)) * smoothstep(0.55, 0.8, h_5)) * 0.13));
        vec3 _e303 = col_22;
        vec3 _e304 = sky_1;
        float _e305 = left;
        col_22 = (_e303 + (_e304 * _e305));
    }
    vec3 _e308 = col_22;
    col_22 = (_e308 * (1.0 - (0.3 * dot(vec2((x_16 * 0.75), (uv_15.y - 0.5)), vec2((x_16 * 0.75), (uv_15.y - 0.5))))));
    vec3 _e327 = col_22;
    vec3 _e334 = film((_e327 * (1.05 + (0.06 * m_36.bass))));
    float _e343 = hash((pixel_3 + vec2((floor((m_36.time * 24.0)) * 7.0))));
    return (_e334 + vec3(((_e343 - 0.5) * 0.012)));
}

vec3 snow(vec2 uv_16, float x_17, vec2 pixel_4, Music m_37) {
    vec3 col_23 = vec3(0.0);
    float left_1 = 1.0;
    int i_25 = 3;
    bool local_9 = false;
    vec3 sky_2 = vec3(0.0);
    int i_26 = 0;
    float h_6 = (1.0 - uv_16.y);
    float t_28 = m_37.time;
    vec3 blue = mix(m_37.b, vec3(0.3, 0.45, 0.78), 0.62);
    vec2 q_21 = vec2((x_17 - 0.44), (h_6 - 0.8));
    vec3 warm_1 = mix(m_37.a, vec3(1.0, 0.72, 0.5), 0.4);
    bool loop_init_26 = true;
    while(true) {
        if (!loop_init_26) {
            int _e176 = i_25;
            i_25 = (_e176 - 1);
        }
        loop_init_26 = false;
        int _e34 = i_25;
        if ((_e34 >= 0)) {
            float _e39 = left_1;
            local_9 = (_e39 > 0.004);
        } else {
            local_9 = false;
        }
        bool _e43 = local_9;
        if (_e43) {
        } else {
            break;
        }
        {
            int _e44 = i_25;
            float n_24 = float(_e44);
            float near_8 = (n_24 / 3.0);
            float _e48 = sq(near_8);
            float tall_4 = mix(0.15, 0.62, _e48);
            float low_2 = (mix(0.27, -0.02, near_8) - 0.025);
            if ((h_6 > ((low_2 + 0.05) + tall_4))) {
                continue;
            }
            float _e69 = noise(vec2(((x_17 * (1.2 + n_24)) + (n_24 * 13.0)), 5.0));
            float ground_1 = (low_2 + (0.05 * _e69));
            float _e74 = px;
            float _e78 = px;
            float snowy = smoothstep((2.0 * _e74), (-2.0 * _e78), (h_6 - ground_1));
            float _e95 = noise(vec2(((x_17 * 3.0) + (n_24 * 9.0)), (h_6 * 14.0)));
            vec3 drift_1 = ((blue * mix(0.27, 0.13, near_8)) * (0.75 + (0.5 * _e95)));
            vec3 _e101 = col_23;
            float _e103 = left_1;
            col_23 = (_e101 + ((drift_1 * snowy) * _e103));
            float _e106 = left_1;
            left_1 = (_e106 * (1.0 - snowy));
            float _e118 = forest(((x_17 + (n_24 * 23.0)) + 30.0), (h_6 - ground_1), tall_4, (n_24 + 1.0));
            int _e132 = i_25;
            float tree = (_e118 * ((_e132 == 3) ? smoothstep(0.42, 0.62, ((abs((x_17 - 0.02)) / 0.9) + (0.12 * (1.0 - h_6)))) : 1.0));
            vec3 dark_1 = mix((blue * 0.17), ((blue * 0.012) + vec3(0.002, 0.003, 0.005)), pow(near_8, 0.55));
            float fog_1 = (exp((-(max((h_6 - ground_1), 0.0)) * mix(16.0, 6.0, near_8))) * mix(0.75, 0.35, near_8));
            vec3 _e163 = col_23;
            float _e168 = left_1;
            col_23 = (_e163 + ((mix(dark_1, (blue * 0.24), fog_1) * tree) * _e168));
            float _e171 = left_1;
            left_1 = (_e171 * (1.0 - tree));
        }
    }
    float _e178 = left_1;
    if ((_e178 > 0.004)) {
        sky_2 = mix((blue * 0.3), (blue * 0.055), smoothstep(0.15, 1.0, h_6));
        float _e200 = clouds(vec2(((x_17 * 1.3) + (t_28 * 0.012)), ((h_6 * 2.6) + 9.0)));
        vec3 _e201 = sky_2;
        sky_2 = (_e201 + ((mix(blue, vec3(0.85, 0.92, 1.0), 0.5) * ((exp((-(length(q_21)) * 4.2)) * 0.42) + (exp((-(length(q_21)) * 15.0)) * 0.55))) * (0.35 + (0.9 * _e200))));
        vec3 _e230 = sky_2;
        sky_2 = (_e230 + ((mix(blue, vec3(1.0), 0.3) * smoothstep(0.5, 0.85, _e200)) * 0.05));
        vec3 _e242 = sky_2;
        float _e247 = sq(((h_6 - 0.24) * 6.5));
        float _e255 = sq(((x_17 + 0.3) * 1.15));
        sky_2 = (_e242 + (((warm_1 * exp(-(_e247))) * exp(-(_e255))) * 0.3));
        vec3 _e262 = col_23;
        vec3 _e263 = sky_2;
        float _e264 = left_1;
        col_23 = (_e262 + (_e263 * _e264));
    }
    bool loop_init_27 = true;
    while(true) {
        if (!loop_init_27) {
            int _e380 = i_26;
            i_26 = (_e380 + 1);
        }
        loop_init_27 = false;
        int _e269 = i_26;
        if ((_e269 < 8)) {
        } else {
            break;
        }
        {
            int _e272 = i_26;
            float n_25 = float(_e272);
            float near_9 = (n_25 / 7.0);
            float size_5 = mix(26.0, 2.6, sqrt(near_9));
            float fall_1 = (t_28 * mix(0.028, 0.1, near_9));
            float sway_2 = ((0.05 * sin((((t_28 * 0.3) + (n_25 * 2.0)) + (uv_16.y * 3.0)))) + ((t_28 * 0.006) * (1.0 + near_9)));
            vec2 g_16 = ((vec2((x_17 + sway_2), (uv_16.y - fall_1)) * size_5) + vec2((n_25 * 21.3)));
            vec2 cell_5 = floor(g_16);
            float _e316 = hash((cell_5 + vec2((n_25 * 11.0))));
            if ((_e316 < 0.45)) {
                continue;
            }
            float r_25 = (mix(0.045, 0.12, near_9) * (0.5 + (0.9 * fract((_e316 * 17.0)))));
            float _e337 = hash((cell_5 + vec2(3.0)));
            float _e341 = hash((cell_5 + vec2(71.0)));
            vec2 c_11 = (vec2(r_25) + ((1.0 - (2.0 * r_25)) * vec2(_e337, _e341)));
            float d_23 = length((fract(g_16) - c_11));
            float _e350 = sq((d_23 / r_25));
            float flake = (exp((-(_e350) * 2.6)) * smoothstep((r_25 * 1.6), r_25, d_23));
            vec3 _e359 = col_23;
            col_23 = (_e359 + (((mix(blue, vec3(1.0), 0.72) * flake) * mix(0.6, 0.1, sqrt(near_9))) * (0.5 + (0.7 * fract((_e316 * 41.0))))));
        }
    }
    vec3 _e382 = col_23;
    col_23 = (_e382 * (1.0 - (0.38 * dot(vec2((x_17 * 0.75), (uv_16.y - 0.5)), vec2((x_17 * 0.75), (uv_16.y - 0.5))))));
    vec3 _e401 = col_23;
    vec3 _e404 = film((_e401 * 1.25));
    float _e412 = hash((pixel_4 + vec2((floor((t_28 * 24.0)) * 7.0))));
    return (_e404 + vec3(((_e412 - 0.5) * 0.012)));
}

vec3 deep(vec2 uv_17, float x_18, vec2 pixel_5, Music m_38) {
    vec3 col_24 = vec3(0.0);
    int i_27 = 0;
    float t_29 = m_38.time;
    vec3 light_2 = mix(m_38.a, vec3(0.55, 0.92, 1.0), 0.6);
    vec3 blue_1 = mix(m_38.b, vec3(0.02, 0.3, 0.55), 0.68);
    col_24 = mix((blue_1 * 0.55), (blue_1 * 0.022), smoothstep(-0.1, 0.95, uv_17.y));
    vec2 q_22 = vec2((x_18 - 0.12), (uv_17.y + 0.34));
    float r_26 = length(q_22);
    float turn_5 = (q_22.x / max(q_22.y, 0.05));
    float _e49 = noise(vec2(((turn_5 * 7.0) + (t_29 * 0.05)), (t_29 * 0.09)));
    float _e60 = noise(vec2(((turn_5 * 17.0) - (t_29 * 0.07)), ((t_29 * 0.13) + 9.0)));
    float _e71 = noise(vec2(((turn_5 * 39.0) + (t_29 * 0.04)), ((t_29 * 0.11) + 20.0)));
    float beam_1 = smoothstep(0.42, 0.95, (((_e49 * 0.55) + (_e60 * 0.32)) + (_e71 * 0.2)));
    vec3 _e83 = col_24;
    float _e92 = sq((turn_5 * 0.75));
    col_24 = (_e83 + ((((light_2 * beam_1) * exp((-(r_26) * 1.75))) * exp(-(_e92))) * (0.75 + (0.3 * m_38.bass))));
    vec3 _e103 = col_24;
    col_24 = (_e103 + ((light_2 * exp((-(r_26) * 2.9))) * 0.75));
    float up_4 = (0.1 / (uv_17.y + 0.055));
    vec2 s_6 = vec2(((x_18 * up_4) * 3.6), ((up_4 * 5.5) + (t_29 * 0.1)));
    float _e131 = noise((s_6 + vec2((t_29 * 0.22), 0.0)));
    float _e143 = noise((((s_6 * 1.9) - vec2((t_29 * 0.18), (t_29 * 0.12))) + vec2(7.0)));
    float net = exp((-(abs(((_e131 + (_e143 * 0.6)) - 0.8))) * 9.0));
    vec3 _e154 = col_24;
    float _e170 = sq(((x_18 - 0.12) * 1.0));
    col_24 = (_e154 + ((((mix(light_2, vec3(1.0), 0.35) * net) * exp((-(uv_17.y) * 8.5))) * exp(-(_e170))) * 0.85));
    bool loop_init_28 = true;
    while(true) {
        if (!loop_init_28) {
            int _e285 = i_27;
            i_27 = (_e285 + 1);
        }
        loop_init_28 = false;
        int _e179 = i_27;
        if ((_e179 < 6)) {
        } else {
            break;
        }
        {
            int _e182 = i_27;
            float n_26 = float(_e182);
            float near_10 = (n_26 / 5.0);
            float size_6 = mix(30.0, 4.5, sqrt(near_10));
            vec2 g_17 = ((vec2(((x_18 + (0.03 * sin(((t_29 * 0.17) + n_26)))) + (t_29 * 0.004)), ((uv_17.y + ((t_29 * 0.007) * (1.0 + near_10))) + (0.02 * sin(((t_29 * 0.23) + (n_26 * 2.0)))))) * size_6) + vec2((n_26 * 13.7)));
            vec2 cell_6 = floor(g_17);
            float _e227 = hash((cell_6 + vec2((n_26 * 5.0))));
            if ((_e227 < 0.62)) {
                continue;
            }
            float z_5 = (mix(0.035, 0.12, near_10) * (0.5 + fract((_e227 * 29.0))));
            float _e246 = hash((cell_6 + vec2(8.0)));
            float _e250 = hash((cell_6 + vec2(33.0)));
            vec2 at_14 = (vec2(z_5) + ((1.0 - (2.0 * z_5)) * vec2(_e246, _e250)));
            float spot_1 = smoothstep(z_5, (z_5 * 0.3), length((fract(g_17) - at_14)));
            vec3 _e261 = col_24;
            col_24 = (_e261 + ((((mix(light_2, vec3(1.0), 0.3) * spot_1) * mix(0.34, 0.05, sqrt(near_10))) * (0.25 + (1.1 * beam_1))) * exp((-(uv_17.y) * 1.3))));
        }
    }
    vec3 _e287 = col_24;
    col_24 = (_e287 * (1.0 - (0.34 * dot(vec2((x_18 * 0.8), (uv_17.y - 0.35)), vec2((x_18 * 0.8), (uv_17.y - 0.35))))));
    vec3 _e306 = col_24;
    vec3 _e309 = film((_e306 * 1.15));
    float _e317 = hash((pixel_5 + vec2((floor((t_29 * 24.0)) * 7.0))));
    return (_e309 + vec3(((_e317 - 0.5) * 0.012)));
}

vec3 toward(vec3 c_1, vec3 to, float much, float apart) {
    float near_11 = dot(normalize((c_1 + vec3(0.02))), normalize((to + vec3(0.02))));
    return mix(c_1, to, mix(apart, much, smoothstep(0.6, 0.9, near_11)));
}

vec3 starry(vec2 p_11) {
    vec3 col_25 = vec3(0.0);
    int i_28 = 0;
    bool loop_init_29 = true;
    while(true) {
        if (!loop_init_29) {
            int _e47 = i_28;
            i_28 = (_e47 + 1);
        }
        loop_init_29 = false;
        int _e6 = i_28;
        if ((_e6 < 3)) {
        } else {
            break;
        }
        {
            int _e9 = i_28;
            float n_27 = float(_e9);
            vec2 g_18 = (((p_11 * (31.0 + (26.0 * n_27))) + vec2((n_27 * 19.7))) + vec2(40.0));
            vec3 _e23 = col_25;
            float _e36 = hash((floor(g_18) + vec2(5.0)));
            float _e38 = star(g_18);
            col_25 = (_e23 + ((mix(vec3(0.62, 0.78, 1.0), vec3(1.0, 0.8, 0.6), _e36) * _e38) * (1.5 - (0.4 * n_27))));
        }
    }
    vec3 _e49 = col_25;
    return _e49;
}

float spikes(vec2 q_20, float size) {
    float r_27 = (length(q_20) + 1e-5);
    if ((r_27 > (size * 4.6))) {
        return 0.0;
    }
    vec2 d_24 = abs(q_20);
    vec2 e_3 = (abs(vec2((q_20.x + q_20.y), (q_20.x - q_20.y))) * 0.7071);
    float _e23 = px;
    float thin_1 = ((size * 0.035) + (_e23 * 0.55));
    float cross_ = (((exp((-(d_24.x) / thin_1)) * exp((-(d_24.y) / size))) + (exp((-(d_24.y) / thin_1)) * exp((-(d_24.x) / size)))) + (0.35 * ((exp((-(e_3.x) / thin_1)) * exp((-(e_3.y) / (size * 0.45)))) + (exp((-(e_3.y) / thin_1)) * exp((-(e_3.x) / (size * 0.45)))))));
    float _e77 = px;
    float _e80 = sq((r_27 / ((size * 0.09) + _e77)));
    return ((((cross_ * 0.55) + (exp(-(_e80)) * 1.6)) + (0.1 * exp((-(r_27) / (size * 0.35))))) * smoothstep((size * 4.6), (size * 2.4), r_27));
}

vec3 earth(vec2 uv_18, float x_19, float sun, vec2 pixel_6, Music m_39) {
    vec3 col_26 = vec3(0.0);
    float t_30 = m_39.time;
    vec3 air_1 = mix(m_39.b, vec3(0.16, 0.48, 1.0), 0.7);
    vec3 warm_2 = mix(m_39.a, vec3(1.0, 0.62, 0.32), 0.6);
    vec3 e_4 = normalize(vec3(x_19, (0.5 - uv_18.y), 1.05));
    vec3 d_25 = vec3(e_4.x, ((e_4.y * 0.94604236) - (e_4.z * 0.32404304)), ((e_4.z * 0.94604236) + (e_4.y * 0.32404304)));
    float along_3 = (-(d_25.y) * 1.1);
    float b_4 = sqrt(((1.1 * 1.1) - (along_3 * along_3)));
    float over = (b_4 - 1.0);
    float turn_6 = (atan((sun / 1.05)) * 1.06);
    vec3 to_4 = vec3((sin(turn_6) * 0.912), -0.4102, (cos(turn_6) * 0.912));
    float near_12 = length((d_25 - to_4));
    float lit_8 = (exp((-(near_12) * 3.4)) + 0.05);
    if ((over > 0.0)) {
        float night_1 = (1.0 - exp((-(over) * 26.0)));
        vec3 _e89 = starry((vec2(x_19, uv_18.y) + vec2(0.0, (t_30 * 0.0012))));
        col_26 = ((_e89 * night_1) * (1.0 - (0.8 * exp((-(near_12) * 3.0)))));
        vec3 _e100 = col_26;
        float _e111 = sq(((over - 0.0185) / 0.0021));
        col_26 = (_e100 + ((mix(air_1, vec3(0.45, 1.0, 0.55), 0.45) * exp(-(_e111))) * 0.055));
    } else {
        float far_7 = (along_3 - sqrt(max((1.0 - (b_4 * b_4)), 0.0)));
        vec3 at_15 = (vec3(0.0, 1.1, 0.0) + (d_25 * far_7));
        vec2 g_19 = vec2(at_15.x, (atan(at_15.z, at_15.y) + (t_30 * 0.0032)));
        float _e139 = px;
        float foot_1 = ((_e139 * far_7) / max(dot(at_15, -(d_25)), 0.03));
        float _e151 = clouds(((g_19 * 4.6) + vec2(2.0)));
        float land = smoothstep(0.44, 0.56, _e151);
        float _e160 = clouds(((g_19 * 21.0) + vec2(11.0)));
        float heart = smoothstep(0.52, 0.86, _e160);
        vec2 cell_7 = ((mat2x2(vec2(0.83, 0.56), vec2(-0.56, 0.83)) * g_19) * 400.0);
        float _e176 = noise((cell_7 * 0.31));
        float lamp_2 = (0.2 + (0.8 * _e176));
        float _e189 = hash((floor(cell_7) + vec2(3.0)));
        float _e194 = hash((floor(cell_7) + vec2(47.0)));
        vec2 at_16 = ((fract(cell_7) - vec2(0.25)) - (0.5 * vec2(_e189, _e194)));
        float _e200 = hash(floor(cell_7));
        float dots = mix(0.16, ((step(0.45, _e200) * exp((-(dot(at_16, at_16)) * 26.0))) * 1.9), clamp((1.25 - (foot_1 * 310.0)), 0.0, 1.0));
        float _e225 = noise(((g_19 * 74.0) + vec2(5.0)));
        float _e238 = noise(((g_19 * 39.0) + vec2(31.0)));
        float street = (exp((-(abs((_e225 - 0.5))) * 30.0)) + exp((-(abs((_e238 - 0.5))) * 42.0)));
        float _e247 = sq(heart);
        float lights = (land * ((_e247 * (0.25 + ((5.0 * dots) * lamp_2))) + ((street * smoothstep(0.4, 0.66, _e160)) * (0.05 + (0.9 * dots)))));
        float _e276 = noise((g_19 * 3.0));
        float _e281 = clouds((((g_19 * vec2(8.0, 6.3)) + vec2((t_30 * 0.002), 20.0)) + vec2((1.4 * _e276))));
        float cover = smoothstep(0.47, 0.74, _e281);
        float _e287 = noise((g_19 * 60.0));
        float grain = (0.6 + (0.8 * _e287));
        col_26 = ((air_1 * (0.01 + (0.012 * land))) + (((mix(vec3(1.0, 0.63, 0.28), m_39.a, 0.25) * lights) * (1.0 - (0.9 * cover))) * (0.95 + (0.35 * m_39.high))));
        vec3 _e317 = col_26;
        col_26 = (_e317 + ((((air_1 * 0.045) + ((warm_2 * 0.38) * exp((-(near_12) * 7.0)))) * cover) * grain));
        vec3 _e331 = col_26;
        col_26 = mix(_e331, (air_1 * (0.03 + (0.55 * lit_8))), (exp((over * 70.0)) * 0.85));
    }
    float blue_2 = ((over > 0.0) ? exp((-(over) / 0.0072)) : exp((over * 95.0)));
    float red = ((over > 0.0) ? exp((-(over) / 0.0024)) : exp((over * 260.0)));
    vec3 _e363 = col_26;
    col_26 = (_e363 + (((air_1 * blue_2) * (0.12 + (1.35 * lit_8))) * (0.85 + (0.35 * m_39.bass))));
    vec3 _e377 = col_26;
    col_26 = (_e377 + (((((warm_2 * red) * lit_8) * lit_8) * 2.3) + (((vec3(1.0, 0.92, 0.82) * red) * exp((-(near_12) * 9.0))) * 1.5)));
    vec3 k_8 = vec3(to_4.x, ((to_4.y * 0.94604236) + (to_4.z * 0.32404304)), ((to_4.z * 0.94604236) - (to_4.y * 0.32404304)));
    vec2 q_23 = (vec2(x_19, (0.5 - uv_18.y)) - ((k_8.xy / vec2(k_8.z)) * 1.05));
    float out_3 = smoothstep(-0.0006, 0.0016, over);
    vec3 _e423 = col_26;
    float _e435 = spikes(q_23, 0.1);
    col_26 = (_e423 + (vec3(1.0, 0.95, 0.88) * (((smoothstep(0.019, 0.013, near_12) * 4.0) * out_3) + (_e435 * 0.7))));
    vec3 _e441 = col_26;
    col_26 = (_e441 + ((warm_2 * (((exp((-(near_12) * 15.0)) * 0.85) + (exp((-(near_12) * 4.5)) * 0.16)) + ((exp((-(abs(q_23.y)) * 95.0)) * exp((-(abs(q_23.x)) * 3.2))) * 0.3))) * (0.9 + (0.25 * m_39.beat))));
    vec3 _e479 = col_26;
    vec3 _e480 = film(_e479);
    float _e488 = hash((pixel_6 + vec2((floor((t_30 * 24.0)) * 7.0))));
    return (_e480 + vec3(((_e488 - 0.5) * 0.012)));
}

float gas(vec2 p_12, float r_1, float soft_1, float t_2) {
    vec2 a_4 = (p_12 / vec2(r_1));
    float u_4 = (t_2 * 0.21);
    float v_4 = (t_2 * 0.13);
    vec2 d_26 = vec2(((a_4.x * cos(u_4)) + (a_4.y * sin(u_4))), ((a_4.y * cos(u_4)) - (a_4.x * sin(u_4))));
    vec2 e_5 = vec2(((a_4.x * cos(v_4)) + (a_4.y * sin(v_4))), ((a_4.y * cos(v_4)) - (a_4.x * sin(v_4))));
    float _e52 = noise(vec2(((r_1 * 1.5) + (d_26.x * 1.6)), ((d_26.y * 2.0) + 6.0)));
    float _e65 = noise(vec2(((r_1 * 5.2) - (e_5.y * 2.1)), ((e_5.x * 2.9) + 19.0)));
    float _e78 = noise(vec2(((r_1 * 17.0) + (d_26.y * 2.7)), ((d_26.x * 4.3) + 40.0)));
    float fine_3 = mix(0.5, _e78, clamp((1.4 - (soft_1 * 17.0)), 0.0, 1.0));
    return (((_e52 * 0.44) + (_e65 * 0.34)) + (fine_3 * 0.22));
}

vec3 abyss(vec2 uv_19, float x_20, vec2 pixel_7, Music m_40) {
    vec3 at_1 = vec3(0.0);
    vec3 dir = vec3(0.0);
    vec3 col_27 = vec3(0.0);
    float left_2 = 1.0;
    bool free = false;
    int i_29 = 0;
    bool local_10 = false;
    float t_31 = m_40.time;
    vec3 _e12 = toward(m_40.a, vec3(1.0, 0.56, 0.26), 0.5, 0.06);
    vec3 cold = mix(m_40.b, vec3(0.25, 0.38, 0.8), 0.45);
    float tip = (0.125 + (0.03 * sin((t_31 * 0.05))));
    float y_7 = (0.43 - uv_19.y);
    vec2 p_27 = vec2(((x_20 * 0.985) + (y_7 * 0.17)), ((y_7 * 0.985) - (x_20 * 0.17)));
    at_1 = (vec3(0.0, sin(tip), -(cos(tip))) * 15.0);
    dir = normalize(vec3(p_27.x, ((p_27.y * cos(tip)) - sin(tip)), (cos(tip) + (p_27.y * sin(tip)))));
    vec3 _e63 = at_1;
    vec3 _e64 = dir;
    vec3 turn_7 = cross(_e63, _e64);
    float spin = dot(turn_7, turn_7);
    bool loop_init_30 = true;
    while(true) {
        if (!loop_init_30) {
            int _e239 = i_29;
            i_29 = (_e239 + 1);
        }
        loop_init_30 = false;
        int _e76 = i_29;
        if ((_e76 < 60)) {
        } else {
            break;
        }
        {
            vec3 _e79 = at_1;
            float r_28 = length(_e79);
            if ((r_28 < 1.0)) {
                break;
            }
            if ((r_28 > (15.0 + 0.5))) {
                free = true;
                break;
            }
            float pace = (r_28 * ((r_28 < 4.0) ? 0.085 : 0.13));
            vec3 _e93 = dir;
            vec3 _e94 = at_1;
            dir = (_e93 + (_e94 * (((-0.75 * spin) * pace) / ((((r_28 * r_28) * r_28) * r_28) * r_28))));
            vec3 _e105 = at_1;
            vec3 _e106 = dir;
            vec3 to_5 = (_e105 + (_e106 * pace));
            float r2_ = length(to_5);
            vec3 _e110 = dir;
            dir = (_e110 + (to_5 * (((-0.75 * spin) * pace) / ((((r2_ * r2_) * r2_) * r2_) * r2_))));
            float _e122 = at_1.y;
            if (((_e122 * to_5.y) < 0.0)) {
                vec3 _e127 = at_1;
                float _e129 = at_1.y;
                float _e131 = at_1.y;
                vec3 hit = mix(_e127, to_5, (_e129 / (_e131 - to_5.y)));
                float d_27 = length(hit.xz);
                if ((d_27 > 2.7)) {
                    local_10 = (d_27 < 12.5);
                } else {
                    local_10 = false;
                }
                bool _e145 = local_10;
                if (_e145) {
                    float _e152 = sq(smoothstep(12.5, 5.0, d_27));
                    float rim_3 = (smoothstep(2.7, 3.3, d_27) * _e152);
                    float _e156 = px;
                    float _e160 = gas(hit.xz, d_27, ((_e156 * 15.0) * 4.0), t_31);
                    vec2 way_4 = (vec2(-(hit.z), hit.x) / vec2(d_27));
                    vec3 _e167 = dir;
                    float shift = (1.0 / (1.0 + ((0.92 * dot(way_4, _e167.xz)) / sqrt(d_27))));
                    float heat_2 = ((pow((3.2 / d_27), 1.35) * shift) * shift);
                    vec3 tint_18 = mix(mix(_e12, cold, (0.55 * smoothstep(5.5, 12.0, d_27))), vec3(1.0, 0.9, 0.78), clamp(((heat_2 * 0.62) - 0.16), 0.0, 0.62));
                    vec3 _e202 = col_27;
                    float _e213 = left_2;
                    col_27 = (_e202 + (((((tint_18 * rim_3) * heat_2) * (0.05 + ((((5.6 * _e160) * _e160) * _e160) * _e160))) * _e213) * ((1.05 + (0.55 * m_40.bass)) + (0.25 * m_40.beat))));
                    float _e226 = left_2;
                    left_2 = (_e226 * (1.0 - (rim_3 * clamp(((_e160 * 1.7) - 0.1), 0.0, 0.96))));
                }
            }
            at_1 = to_5;
        }
    }
    float ring_3 = abs((sqrt(spin) - 2.62));
    vec3 _e245 = col_27;
    float _e255 = left_2;
    col_27 = (_e245 + ((((mix(_e12, vec3(1.0), 0.6) * exp((-(ring_3) * 26.0))) * _e255) * (0.3 + (0.35 * m_40.high))) * (1.0 - (1.6 * p_27.x))));
    bool _e270 = free;
    if (_e270) {
        float _e272 = dir.x;
        float _e274 = dir.z;
        float _e277 = dir.y;
        vec3 _e278 = dir;
        vec2 sky_3 = vec2(atan(_e272, _e274), asin(clamp((_e277 / length(_e278)), -1.0, 1.0)));
        float _e295 = clouds(((sky_3 * vec2(1.6, 2.6)) + vec2((t_31 * 0.002), 6.0)));
        float clear = smoothstep(0.03, 0.12, length((sky_3 + vec2(0.0, tip))));
        vec3 _e303 = col_27;
        vec3 _e309 = starry((sky_3 + vec2((t_31 * 0.0015), 0.0)));
        float _e315 = sq(_e295);
        float _e320 = left_2;
        col_27 = (_e303 + ((((_e309 * 0.9) * clear) + ((mix(cold, _e12, 0.25) * _e315) * 0.1)) * _e320));
    }
    vec3 _e323 = col_27;
    col_27 = (_e323 + (((_e12 * exp((-(abs(p_27.y)) * 8.0))) * exp((-(abs(p_27.x)) * 2.1))) * (0.11 + (0.1 * m_40.bass))));
    vec3 _e345 = col_27;
    vec3 _e346 = film(_e345);
    float _e354 = hash((pixel_7 + vec2((floor((t_31 * 24.0)) * 7.0))));
    return (_e346 + vec3(((_e354 - 0.5) * 0.012)));
}

vec3 nebula(vec2 uv_20, float x_21, vec2 pixel_8, Music m_41) {
    vec3 col_28 = vec3(0.0);
    int i_30 = 0;
    float t_32 = m_41.time;
    vec3 _e12 = toward(m_41.b, vec3(0.12, 0.36, 0.72), 0.5, 0.88);
    vec3 _e20 = toward(m_41.a, vec3(1.0, 0.46, 0.24), 0.42, 0.06);
    vec2 p_28 = vec2((x_21 + (t_32 * 0.0035)), uv_20.y);
    float _e33 = clouds(((p_28 * 1.4) + vec2((t_32 * 0.006), 3.0)));
    float _e43 = clouds(((p_28 * 1.4) + vec2(8.3, (1.7 - (t_32 * 0.005)))));
    vec2 bend_3 = (vec2(_e33, _e43) - vec2(0.5));
    vec2 g_20 = ((p_28 * vec2(1.9, 1.5)) + (bend_3 * 2.3));
    float rise_2 = ((((uv_20.y - 0.6) * 1.15) - (0.16 * x_21)) + (0.14 * bend_3.x));
    float _e70 = clouds((g_20 + vec2(4.0)));
    float _e79 = clouds((((g_20 * 4.3) + (bend_3 * 3.0)) + vec2(13.0)));
    float _e88 = mist((((g_20 * 14.0) + (bend_3 * 9.0)) + vec2(41.0)));
    float d_28 = (((_e70 + ((_e79 - 0.5) * 0.19)) + ((_e88 - 0.5) * 0.055)) + rise_2);
    vec2 light_3 = vec2(0.26, -0.96);
    float _e109 = mist(((g_20 + (light_3 * 0.17)) + vec2(4.0)));
    float above = ((_e109 + rise_2) - 0.12);
    float wall = smoothstep(0.47, 0.6, d_28);
    float crest_1 = exp((-(abs((d_28 - 0.535))) * 17.0));
    float folds = clamp((((d_28 - above) * 3.4) - 0.12), 0.0, 1.0);
    float _e143 = mist((((p_28 * vec2(1.1, 1.5)) - (bend_3 * 1.7)) + vec2(20.0, (t_32 * 0.004))));
    float _e144 = sq(_e143);
    col_28 = ((_e12 * ((0.06 + (0.6 * _e144)) + (0.36 * exp((-(max((0.55 - d_28), 0.0)) * 5.0))))) * (0.9 + (0.35 * m_41.mid)));
    vec3 _e168 = col_28;
    col_28 = (_e168 + ((mix(_e12, _e20, 0.55) * smoothstep(0.52, 0.84, _e143)) * 0.16));
    if ((d_28 < 0.6)) {
        vec3 _e180 = col_28;
        vec3 _e186 = starry(((p_28 * 1.1) + vec2(3.0)));
        float _e189 = star((p_28 * 140.0));
        col_28 = (_e180 + ((_e186 + vec3((_e189 * 0.7))) * (1.0 - (0.85 * smoothstep(0.42, 0.56, d_28)))));
    }
    vec3 inside_1 = ((_e20 * (0.018 + (((0.95 * folds) * folds) * ((0.1 + (0.75 * _e79)) + (0.75 * _e88))))) + ((mix(_e20, _e12, 0.6) * 0.055) * _e79));
    vec3 _e223 = col_28;
    col_28 = mix(_e223, (inside_1 * exp((-(max((d_28 - 0.62), 0.0)) * 1.7))), wall);
    vec3 _e234 = col_28;
    float _e242 = sq(_e79);
    col_28 = (_e234 + (((mix(_e20, vec3(1.0, 0.86, 0.72), 0.55) * crest_1) * ((0.05 + ((1.5 * _e242) * _e88)) + (0.34 * folds))) * (0.95 + (0.45 * m_41.bass))));
    bool loop_init_31 = true;
    while(true) {
        if (!loop_init_31) {
            int _e337 = i_30;
            i_30 = (_e337 + 1);
        }
        loop_init_31 = false;
        int _e261 = i_30;
        if ((_e261 < 9)) {
        } else {
            break;
        }
        {
            int _e264 = i_30;
            float n_28 = float(_e264);
            float _e268 = hash(vec2(n_28, 3.0));
            float _e273 = hash(vec2(n_28, 21.0));
            float w_6 = fract((_e268 + ((t_32 * 0.0011) * (1.0 + (0.6 * _e273)))));
            float _e287 = hash(vec2(n_28, 7.0));
            float _e288 = sq(_e287);
            vec2 s_7 = vec2((1.15 - (2.3 * w_6)), (0.04 + (0.8 * _e288)));
            float _e296 = hash(vec2(n_28, 14.0));
            float size_7 = (0.022 + (0.085 * pow(_e296, 3.0)));
            float _e313 = hash(vec2(n_28, 33.0));
            vec3 tone = mix(vec3(0.72, 0.85, 1.0), vec3(1.0, 0.84, 0.7), _e313);
            vec3 _e315 = col_28;
            float _e319 = spikes((vec2(x_21, uv_20.y) - s_7), size_7);
            col_28 = (_e315 + ((((tone * _e319) * (0.8 + (0.25 * m_41.high))) * smoothstep(0.0, 0.05, w_6)) * smoothstep(1.0, 0.95, w_6)));
        }
    }
    vec3 _e339 = col_28;
    col_28 = (_e339 * (1.0 - (0.26 * dot(vec2((x_21 * 0.75), (uv_20.y - 0.5)), vec2((x_21 * 0.75), (uv_20.y - 0.5))))));
    vec3 _e358 = col_28;
    vec3 _e361 = film((_e358 * 1.05));
    float _e369 = hash((pixel_8 + vec2((floor((t_32 * 24.0)) * 7.0))));
    return (_e361 + vec3(((_e369 - 0.5) * 0.012)));
}

float ringlets(float r_2, float soft_2) {
    bool local_11 = false;
    if (!((r_2 < 1.2))) {
        local_11 = (r_2 > 2.32);
    } else {
        local_11 = true;
    }
    bool _e10 = local_11;
    if (_e10) {
        return 0.0;
    }
    float _e16 = noise(vec2((r_2 * 31.0), 3.0));
    float _e23 = noise(vec2((r_2 * 118.0), 8.0));
    float _e40 = noise(vec2((r_2 * 390.0), 1.0));
    float fine_4 = (((_e16 * 0.45) + (mix(0.5, _e23, clamp((1.4 - (soft_2 * 118.0)), 0.0, 1.0)) * 0.33)) + (mix(0.5, _e40, clamp((1.4 - (soft_2 * 390.0)), 0.0, 1.0)) * 0.22));
    float e_6 = (0.006 + soft_2);
    float faint = ((smoothstep(1.22, 1.3, r_2) * smoothstep(1.53, 1.5, r_2)) * 0.24);
    float bright_1 = (smoothstep(1.5, 1.58, r_2) * smoothstep((1.95 + e_6), (1.95 - e_6), r_2));
    float _e89 = sq(((r_2 - 2.2) / e_6));
    float outer = (((smoothstep((2.03 - e_6), (2.03 + e_6), r_2) * smoothstep((2.27 + e_6), (2.27 - e_6), r_2)) * 0.68) * (1.0 - (0.9 * exp(-(_e89)))));
    return clamp((((faint + bright_1) + outer) * (0.22 + (1.25 * fine_4))), 0.0, 1.0);
}

vec3 rings(vec2 uv_21, float x_22, vec2 pixel_9, Music m_42) {
    vec3 col_29 = vec3(0.0);
    float dark = 0.0;
    bool local_12 = false;
    bool local_13 = false;
    bool local_14 = false;
    int i_31 = 0;
    bool local_15 = false;
    bool local_16 = false;
    float t_33 = m_42.time;
    vec2 q_24 = (vec2((x_22 - 0.27), (0.4 - uv_21.y)) / vec2(0.335));
    vec2 p_29 = vec2(((q_24.x * 0.927) + (q_24.y * 0.375)), ((q_24.y * 0.927) - (q_24.x * 0.375)));
    vec3 light_4 = vec3(-0.8402916, 0.31510937, 0.44115308);
    float tip_1 = (0.235 + (0.035 * sin((t_33 * 0.021))));
    vec3 up_5 = vec3(0.0, cos(tip_1), sin(tip_1));
    float _e45 = px;
    float soft_4 = (_e45 / 0.335);
    vec3 _e54 = toward(m_42.a, vec3(1.0, 0.82, 0.6), 0.66, 0.06);
    vec3 _e62 = toward(m_42.b, vec3(0.6, 0.38, 0.24), 0.68, 0.06);
    vec3 brown = (_e62 * 0.9);
    vec3 _e70 = starry(vec2((x_22 + (t_33 * 0.0012)), uv_21.y));
    float _e87 = clouds(((vec2(x_22, uv_21.y) * 1.7) + vec2(30.0)));
    float _e88 = sq(_e87);
    col_29 = ((_e70 * 0.9) + ((mix(m_42.b, vec3(0.2, 0.3, 0.6), 0.5) * _e88) * 0.05));
    vec3 _e94 = col_29;
    col_29 = (_e94 + ((_e54 * exp((-(length(vec2((x_22 + 1.05), (uv_21.y - 0.12)))) * 2.6))) * 0.16));
    float r_29 = length(p_29);
    float ball = clamp((((1.0 - r_29) / soft_4) + 0.5), 0.0, 1.0);
    float front = sqrt(max((1.0 - (r_29 * r_29)), 0.0));
    if ((ball > 0.0)) {
        vec3 at_17 = vec3(p_29, front);
        float lat = dot(at_17, up_5);
        float lon = (atan(at_17.x, ((at_17.z * up_5.y) - (at_17.y * up_5.z))) + (t_33 * 0.012));
        float _e146 = noise(vec2((lon * 5.0), (lat * 17.0)));
        float _e158 = noise(vec2(((lon * 13.0) + 7.0), (lat * 41.0)));
        float curl = (((_e146 - 0.5) * 0.03) + ((_e158 - 0.5) * 0.013));
        float _e171 = noise(vec2((((lat + curl) * 5.5) + 20.0), 1.0));
        float _e181 = noise(vec2((((lat + curl) * 17.0) + 20.0), 5.0));
        float _e194 = noise(vec2((((lat + (curl * 1.6)) * 47.0) + 60.0), 9.0));
        float belt = (((_e171 * 0.36) + (_e181 * 0.36)) + (_e194 * 0.28));
        vec3 skin = ((mix(_e54, brown, (0.85 * smoothstep(0.22, 0.82, belt))) * (1.12 - (0.42 * belt))) * (1.0 - ((0.25 * lat) * lat)));
        float sun_2 = dot(at_17, light_4);
        float day_2 = (smoothstep(-0.1, 0.35, sun_2) * (0.1 + (0.95 * max(sun_2, 0.0))));
        float way_5 = (-(lat) / dot(light_4, up_5));
        if ((way_5 > 0.0)) {
            float _e238 = ringlets(length((at_17 + (light_4 * way_5))), (soft_4 * 2.0));
            dark = _e238;
        }
        float _e240 = dark;
        vec3 globe = ((((skin * day_2) * (1.0 - (0.86 * _e240))) * mix(0.62, 1.0, sqrt(front))) + (((mix(_e54, vec3(1.0), 0.3) * pow((1.0 - front), 4.0)) * smoothstep(-0.05, 0.6, sun_2)) * 0.3));
        vec3 _e267 = col_29;
        col_29 = mix(_e267, (globe * 1.15), ball);
    }
    float deep_5 = ((-(p_29.y) * up_5.y) / up_5.z);
    float far_8 = length(vec3(p_29, deep_5));
    if ((far_8 > 1.2)) {
        local_12 = (far_8 < 2.32);
    } else {
        local_12 = false;
    }
    bool _e286 = local_12;
    if (_e286) {
        if (!((r_29 > 1.0))) {
            local_14 = (deep_5 > front);
        } else {
            local_14 = true;
        }
        bool _e296 = local_14;
        local_13 = _e296;
    } else {
        local_13 = false;
    }
    bool _e298 = local_13;
    if (_e298) {
        float _e305 = ringlets(far_8, ((((soft_4 / up_5.z) * abs(deep_5)) / far_8) + soft_4));
        vec3 at_18 = vec3(p_29, deep_5);
        float back_1 = dot(at_18, light_4);
        float shade_1 = ((back_1 < 0.0) ? smoothstep(0.97, 1.03, length((at_18 - (light_4 * back_1)))) : 1.0);
        float _e322 = noise(vec2((far_8 * 12.0), 40.0));
        vec3 tone_1 = (mix(_e54, brown, (0.45 * _e322)) * 0.92);
        float _e339 = sq((((far_8 - 1.25) - (1.1 * fract((t_33 * 0.16)))) * 6.0));
        float wave = (m_42.bass * exp(-(_e339)));
        vec3 _e343 = col_29;
        col_29 = mix(_e343, ((tone_1 * (0.72 + (0.9 * wave))) * (0.02 + (0.98 * shade_1))), (_e305 * 0.94));
    }
    bool loop_init_32 = true;
    while(true) {
        if (!loop_init_32) {
            int _e455 = i_31;
            i_31 = (_e455 + 1);
        }
        loop_init_32 = false;
        int _e359 = i_31;
        if ((_e359 < 3)) {
        } else {
            break;
        }
        {
            int _e362 = i_31;
            float n_29 = float(_e362);
            float turn_8 = (((t_33 * (0.021 - (0.005 * n_29))) + (n_29 * 2.2)) + 2.5);
            float away = (2.75 + (0.62 * n_29));
            vec3 c_12 = vec3((cos(turn_8) * away), ((-(up_5.z) * sin(turn_8)) * away), ((up_5.y * sin(turn_8)) * away));
            float size_8 = (0.03 + (0.012 * n_29));
            vec2 d_29 = ((p_29 - c_12.xy) / vec2(size_8));
            float off_3 = length(d_29);
            if ((off_3 < 1.3)) {
                if (!((c_12.z > 0.0))) {
                    local_16 = (r_29 > 1.0);
                } else {
                    local_16 = true;
                }
                bool _e412 = local_16;
                local_15 = _e412;
            } else {
                local_15 = false;
            }
            bool _e414 = local_15;
            if (_e414) {
                vec3 face = vec3(d_29, sqrt(max((1.0 - (off_3 * off_3)), 0.0)));
                float _e432 = noise(((d_29 * 3.0) + vec2((n_29 * 9.0))));
                vec3 grey = (mix(vec3(0.75), _e54, 0.4) * (0.7 + (0.5 * _e432)));
                vec3 _e438 = col_29;
                col_29 = mix(_e438, (grey * smoothstep(-0.05, 0.9, dot(face, light_4))), clamp(((((1.0 - off_3) * size_8) / soft_4) + 0.5), 0.0, 1.0));
            }
        }
    }
    vec3 _e457 = col_29;
    col_29 = (_e457 * (1.0 - (0.24 * dot(vec2((x_22 * 0.75), (uv_21.y - 0.5)), vec2((x_22 * 0.75), (uv_21.y - 0.5))))));
    vec3 _e476 = col_29;
    vec3 _e479 = film((_e476 * 1.1));
    float _e487 = hash((pixel_9 + vec2((floor((t_33 * 24.0)) * 7.0))));
    return (_e479 + vec3(((_e487 - 0.5) * 0.012)));
}

vec3 milky(vec2 p_13, Music m_43) {
    vec3 col_30 = vec3(0.0);
    vec3 _e9 = toward(m_43.b, vec3(0.3, 0.48, 0.92), 0.6, 0.88);
    vec3 _e17 = toward(m_43.a, vec3(1.0, 0.7, 0.46), 0.52, 0.06);
    float turn_9 = (0.98 + (m_43.time * 0.0005));
    vec2 c_13 = (p_13 - vec2(0.2, 0.27));
    vec2 s_8 = vec2(((c_13.x * cos(turn_9)) + (c_13.y * sin(turn_9))), ((c_13.y * cos(turn_9)) - (c_13.x * sin(turn_9))));
    float _e47 = mist(((s_8 * 2.3) + vec2(5.0)));
    float bend_4 = (_e47 - 0.5);
    float off_4 = (s_8.y + (bend_4 * 0.15));
    float _e59 = sq(((s_8.x - 0.02) * 2.0));
    float core = exp(-(_e59));
    float _e66 = sq((off_4 * mix(10.0, 6.4, core)));
    float band_2 = exp(-(_e66));
    float _e74 = clouds(((s_8 * 11.0) + vec2(2.0)));
    float _e89 = clouds(((vec2((s_8.x * 3.4), (s_8.y * 8.5)) + vec2((bend_4 * 3.0))) + vec2(9.0)));
    float dust_1 = (_e89 + ((_e74 - 0.5) * 0.1));
    float _e102 = sq(((off_4 + 0.012) * 10.5));
    float lane_1 = (smoothstep(0.36, 0.6, dust_1) * exp(-(_e102)));
    float _e111 = sq(_e74);
    float glow_2 = (((band_2 * (0.15 + (0.6 * core))) * ((0.06 + (1.5 * _e111)) + (0.35 * _e74))) * (1.0 - (0.93 * lane_1)));
    col_30 = ((mix(_e9, _e17, clamp((((core * band_2) * 1.25) + (0.15 * lane_1)), 0.0, 1.0)) * glow_2) * (1.0 + (0.25 * m_43.bass)));
    vec3 _e143 = col_30;
    float _e156 = noise(((s_8 * 13.0) + vec2(70.0)));
    col_30 = (_e143 + (((mix(m_43.a, vec3(1.0, 0.3, 0.42), 0.55) * smoothstep(0.66, 0.88, _e156)) * band_2) * 0.14));
    float _e170 = star(((s_8 * 118.0) + vec2(9.0)));
    float _e176 = star(((s_8 * 167.0) + vec2(77.0)));
    float many_3 = (_e170 + _e176);
    vec3 _e178 = col_30;
    vec3 _e179 = starry(s_8);
    col_30 = (_e178 + ((_e179 * (0.75 + (0.5 * m_43.high))) + (((mix(vec3(1.0), _e17, 0.3) * many_3) * (0.12 + (1.1 * band_2))) * (1.0 - (0.75 * lane_1)))));
    vec3 _e203 = col_30;
    float _e233 = sq(((p_13.x + 0.35) * 1.3));
    col_30 = (_e203 + (((mix(_e9, vec3(0.3, 0.75, 0.55), 0.35) * exp((-(max(p_13.y, 0.0)) * 5.0))) * 0.085) + (((_e17 * exp((-(max(p_13.y, 0.0)) * 13.0))) * exp(-(_e233))) * 0.22)));
    vec3 _e241 = col_30;
    return (_e241 + (_e9 * 0.012));
}

vec3 lake(vec2 uv_22, float x_23, vec2 pixel_10, Music m_44) {
    vec2 p_14 = vec2(0.0);
    float far_1 = 0.0;
    float near = 0.0;
    vec3 col_31 = vec3(0.0);
    float t_34 = m_44.time;
    float h_7 = (0.655 - uv_22.y);
    p_14 = vec2(x_23, h_7);
    float d_30 = max(-(h_7), 0.0);
    if ((h_7 < 0.0)) {
        float z_6 = (0.12 / (d_30 + 0.02));
        float _e31 = noise(vec2((((x_23 * z_6) * 4.0) + (t_34 * 0.1)), ((z_6 * 22.0) + (t_34 * 0.32))));
        float _e44 = noise(vec2((((x_23 * z_6) * 9.0) - (t_34 * 0.16)), ((z_6 * 47.0) - (t_34 * 0.25))));
        float wave_1 = ((_e31 + (0.6 * _e44)) - 0.8);
        p_14 = vec2((x_23 + (wave_1 * 0.01)), max(((d_30 * 1.04) + ((wave_1 * d_30) * 0.13)), 0.0));
    }
    float _e65 = p_14.y;
    if ((_e65 < 0.29)) {
        float _e69 = p_14.x;
        float _e74 = rocks(((_e69 * 1.7) + 11.4));
        float _e80 = p_14.x;
        far_1 = (0.015 + ((0.21 * pow(_e74, 1.5)) * (0.55 + (0.75 * smoothstep(0.0, 0.9, abs((_e80 - 0.12)))))));
    }
    float _e97 = p_14.y;
    if ((_e97 < 0.47)) {
        float _e101 = p_14.x;
        float _e106 = rocks(((_e101 * 1.1) + 2.7));
        float _e112 = p_14.x;
        near = (0.003 + ((0.46 * pow(_e106, 1.4)) * smoothstep(0.32, 1.0, abs((_e112 + 0.06)))));
    }
    vec3 air_2 = mix(m_44.b, vec3(0.22, 0.34, 0.62), 0.6);
    float _e132 = far_1;
    float _e134 = p_14.y;
    float _e137 = px;
    float _e146 = near;
    float _e148 = p_14.y;
    float _e151 = px;
    float hill = max(clamp(((((_e132 - _e134) / _e137) * 0.7) + 0.5), 0.0, 1.0), clamp(((((_e146 - _e148) / _e151) * 0.7) + 0.5), 0.0, 1.0));
    if ((hill < 1.0)) {
        vec2 _e163 = p_14;
        vec3 _e164 = milky(_e163, m_44);
        col_31 = _e164;
    }
    float _e165 = near;
    float _e167 = p_14.y;
    float _e170 = px;
    float close = clamp(((((_e165 - _e167) / _e170) * 0.7) + 0.5), 0.0, 1.0);
    float _e187 = p_14.y;
    vec3 rock_1 = (mix((air_2 * 0.055), (air_2 * 0.012), close) + (((air_2 * 0.05) * exp((-(_e187) * 30.0))) * (1.0 - close)));
    vec3 _e197 = col_31;
    col_31 = mix(_e197, rock_1, hill);
    vec2 hut = vec2((x_23 + 0.47), (h_7 - 0.012));
    vec3 window = mix(m_44.a, vec3(1.0, 0.62, 0.26), 0.6);
    if ((h_7 < 0.0)) {
        vec3 _e213 = col_31;
        col_31 = ((_e213 * (0.62 * exp((-(d_30) * 0.9)))) + (air_2 * 0.01));
        vec3 _e224 = col_31;
        float _e227 = p_14.x;
        col_31 = (_e224 + (((window * exp((-(abs((hut.x + ((_e227 - x_23) * 2.0)))) * 190.0))) * exp((-(d_30) * 17.0))) * 0.55));
        vec3 _e246 = col_31;
        col_31 = (_e246 + ((air_2 * exp((-(d_30) * 60.0))) * 0.05));
    } else {
        float k_9 = floor((t_34 / 13.0));
        float s_9 = ((t_34 - (k_9 * 13.0)) / 0.9);
        if ((s_9 < 1.0)) {
            float _e267 = hash(vec2(k_9, 2.0));
            float _e274 = hash(vec2(k_9, 9.0));
            vec2 start = vec2((-0.65 + (1.1 * _e267)), (0.46 + (0.16 * _e274)));
            float _e282 = hash(vec2(k_9, 4.0));
            vec2 way_6 = normalize(vec2((0.8 - (1.6 * _e282)), -0.42));
            vec2 q_25 = ((vec2(x_23, h_7) - start) - ((way_6 * s_9) * 0.36));
            float back_2 = -(dot(q_25, way_6));
            vec3 _e298 = col_31;
            float _e313 = px;
            col_31 = (_e298 + (((((vec3(0.9, 0.96, 1.0) * exp((-(abs(((q_25.x * way_6.y) - (q_25.y * way_6.x)))) / (_e313 * 1.1)))) * ((back_2 > 0.0) ? exp((-(back_2) * 13.0)) : 0.0)) * sin((s_9 * 3.1416))) * 1.3) * (1.0 - hill)));
        }
    }
    vec3 _e338 = col_31;
    col_31 = (_e338 + (window * ((exp((-(length(hut)) * 420.0)) * 2.6) + (exp((-(length(hut)) * 60.0)) * 0.2))));
    vec3 _e356 = col_31;
    col_31 = (_e356 * (1.0 - (0.3 * dot(vec2((x_23 * 0.75), (uv_22.y - 0.5)), vec2((x_23 * 0.75), (uv_22.y - 0.5))))));
    vec3 _e375 = col_31;
    vec3 _e378 = film((_e375 * 1.6));
    float _e386 = hash((pixel_10 + vec2((floor((t_34 * 24.0)) * 7.0))));
    return (_e378 + vec3(((_e386 - 0.5) * 0.012)));
}

vec3 curtains(vec2 p_15, int steps, float jitter, Music m_45) {
    vec3 col_32 = vec3(0.0);
    int i_32 = 0;
    float t_35 = m_45.time;
    vec3 low_3 = mix(m_45.a, vec3(0.02, 1.0, 0.46), 0.84);
    vec3 top = mix(m_45.b, vec3(0.55, 0.12, 1.0), 0.66);
    vec3 dir_5 = vec3(p_15.x, (p_15.y + 0.1), 1.0);
    float sharp = min(1.0, (((0.065 * float(steps)) * dir_5.y) / length(dir_5.xz)));
    bool loop_init_33 = true;
    while(true) {
        if (!loop_init_33) {
            int _e182 = i_32;
            i_32 = (_e182 + 1);
        }
        loop_init_33 = false;
        int _e40 = i_32;
        if ((_e40 < steps)) {
        } else {
            break;
        }
        {
            int _e42 = i_32;
            float k_10 = ((float(_e42) + jitter) / float(steps));
            vec2 at_19 = ((dir_5.xz * (1.0 + (0.95 * k_10))) / vec2(dir_5.y));
            vec2 way_7 = ((at_19 * vec2(0.8, 0.62)) + vec2((t_35 * 0.012), (-(t_35) * 0.008)));
            float bend_5 = ((0.75 + (0.42 * sin(((way_7.x * 2.1) + (1.3 * sin(((way_7.y * 1.7) + 0.6))))))) + (0.33 * sin((((way_7.y * 2.7) - (way_7.x * 1.1)) + 2.0))));
            float _e111 = noise(vec2(((way_7.x * 0.7) + bend_5), (((way_7.y * 1.25) - (bend_5 * 0.6)) + (t_35 * 0.01))));
            float sheet = ((exp(((-(abs((_e111 - 0.5))) * 30.0) * sharp)) + (0.45 * exp(((-(abs((_e111 - 0.7))) * 40.0) * sharp)))) * (0.35 + (0.65 * sharp)));
            if ((sheet < 0.03)) {
                continue;
            }
            float _e151 = noise(vec2((((at_19.x * 11.0) + (bend_5 * 8.0)) + (t_35 * 0.12)), (at_19.y * 0.7)));
            float _e152 = sq(_e151);
            float fold_3 = ((0.22 + (1.1 * _e152)) + (0.45 * _e111));
            float rise_3 = ((exp((-(k_10) * 3.3)) + 0.1) * smoothstep(0.0, 0.05, (k_10 + 0.012)));
            vec3 _e172 = col_32;
            col_32 = (_e172 + (((mix(low_3, top, smoothstep(0.1, 0.75, k_10)) * sheet) * fold_3) * rise_3));
        }
    }
    vec3 _e184 = col_32;
    return (((_e184 / vec3(float(steps))) * smoothstep(-0.02, 0.1, p_15.y)) * ((5.6 + (2.6 * m_45.bass)) + (1.0 * m_45.beat)));
}

vec3 aurora_lake(vec2 uv_23, float x_24, vec2 pixel_11, Music m_46) {
    float wood = 0.0;
    vec3 col_33 = vec3(0.0);
    float t_36 = m_46.time;
    float h_8 = (0.675 - uv_23.y);
    float jitter_1 = fract((52.982 * fract(dot(pixel_11, vec2(0.06711056, 0.00583715)))));
    vec3 glow_3 = mix(m_46.a, vec3(0.18, 1.0, 0.52), 0.66);
    vec3 night_2 = mix(m_46.b, vec3(0.1, 0.22, 0.46), 0.62);
    float y_8 = abs(h_8);
    float side_6 = abs((x_24 + 0.05));
    float _e40 = forest((x_24 + 12.0), (y_8 - 0.001), 0.045, 4.0);
    wood = _e40;
    if ((side_6 > 0.22)) {
        float _e44 = wood;
        float _e57 = forest((x_24 + 31.0), (y_8 + (0.1 * (1.0 - smoothstep(0.22, 0.62, side_6)))), 0.105, 9.0);
        wood = max(_e44, _e57);
    }
    if ((side_6 > 0.46)) {
        float _e61 = wood;
        float _e74 = forest((x_24 + 57.0), (y_8 + (0.26 * (1.0 - smoothstep(0.46, 0.8, side_6)))), 0.27, 6.0);
        wood = max(_e61, _e74);
    }
    if ((h_8 >= 0.0)) {
        float _e81 = wood;
        if ((_e81 < 1.0)) {
            vec3 _e96 = starry(vec2((x_24 + (t_36 * 0.0006)), uv_23.y));
            col_33 = ((night_2 * mix(0.16, 0.05, smoothstep(0.0, 0.6, h_8))) + ((_e96 * 0.75) * smoothstep(0.02, 0.25, h_8)));
            vec3 _e104 = col_33;
            vec3 _e107 = curtains(vec2(x_24, h_8), 16, jitter_1, m_46);
            col_33 = (_e104 + (_e107 + ((glow_3 * exp((-(h_8) * 8.0))) * 0.045)));
        }
        vec3 _e117 = col_33;
        float _e125 = wood;
        col_33 = mix(_e117, ((night_2 * 0.012) + vec3(0.001, 0.002, 0.003)), _e125);
    } else {
        float z_7 = (0.14 / (y_8 + 0.03));
        float _e137 = noise(vec2(((x_24 * z_7) * 5.0), (z_7 * 14.0)));
        float rough_1 = (_e137 - 0.5);
        vec3 _e151 = curtains(vec2((x_24 + (rough_1 * 0.03)), ((y_8 * 0.95) + ((rough_1 * y_8) * 0.22))), 8, jitter_1, m_46);
        vec3 sky_4 = (_e151 + (night_2 * 0.1));
        float _e163 = clouds(vec2((((x_24 * z_7) * 1.7) + 6.0), (z_7 * 5.2)));
        float drift_2 = smoothstep(0.5, 0.72, _e163);
        float _e175 = noise(vec2((((x_24 * z_7) * 2.6) + 3.0), (z_7 * 4.4)));
        float crack_1 = (exp(((-(abs((_e175 - 0.5))) * 85.0) / z_7)) * 0.35);
        float _e207 = noise(vec2(((x_24 * z_7) * 21.0), (z_7 * 40.0)));
        col_33 = mix(((sky_4 * 0.5) + ((glow_3 * crack_1) * 0.05)), (((night_2 * 0.26) + (glow_3 * (0.07 + (0.06 * m_46.bass)))) * (0.75 + (0.5 * _e207))), (drift_2 * 0.75));
        vec3 _e216 = col_33;
        float _e217 = wood;
        col_33 = (_e216 * (1.0 - ((0.8 * _e217) * exp((-(y_8) * 9.0)))));
        vec3 _e228 = col_33;
        col_33 = mix(_e228, ((night_2 * 0.1) + (glow_3 * 0.03)), (exp((-(y_8) * 70.0)) * 0.7));
    }
    vec3 _e241 = col_33;
    col_33 = (_e241 * (1.0 - (0.32 * dot(vec2((x_24 * 0.75), (uv_23.y - 0.5)), vec2((x_24 * 0.75), (uv_23.y - 0.5))))));
    vec3 _e260 = col_33;
    vec3 _e263 = film((_e260 * 1.15));
    float _e271 = hash((pixel_11 + vec2((floor((t_36 * 24.0)) * 7.0))));
    return (_e263 + vec3(((_e271 - 0.5) * 0.012)));
}

vec4 light(uint show, vec2 uv_24, vec2 size_1, vec2 center_1, float scale, float gain, Music m_47, vec2 pixel_12) {
    vec3 whole = vec3(0.0);
    vec3 col_34 = vec3(0.0);
    if ((show == RECORD)) {
        vec4 _e11 = record(uv_24, size_1.y, m_47);
        return _e11;
    }
    px = (1.0 / size_1.y);
    float wide_3 = ((size_1.x / size_1.y) / scale);
    vec2 q_26 = (((uv_24 - center_1) * vec2(wide_3, (1.0 / scale))) + vec2(1e-6));
    float x_27 = ((uv_24.x - 0.5) * wide_3);
    if ((show >= ROAD)) {
        float tall_5 = (size_1.x / size_1.y);
        switch(show) {
            case 29u: {
                vec3 _e44 = road(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e44;
                break;
            }
            case 30u: {
                vec3 _e49 = pane(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e49;
                break;
            }
            case 32u: {
                vec3 _e54 = peaks(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e54;
                break;
            }
            case 33u: {
                vec3 _e59 = snow(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e59;
                break;
            }
            case 34u: {
                vec3 _e64 = deep(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e64;
                break;
            }
            case 35u: {
                vec3 _e73 = earth(uv_24, ((uv_24.x - 0.5) * tall_5), ((center_1.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e73;
                break;
            }
            case 36u: {
                vec3 _e78 = abyss(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e78;
                break;
            }
            case 37u: {
                vec3 _e83 = nebula(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e83;
                break;
            }
            case 38u: {
                vec3 _e88 = rings(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e88;
                break;
            }
            case 39u: {
                vec3 _e93 = lake(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e93;
                break;
            }
            case 40u: {
                vec3 _e98 = aurora_lake(uv_24, ((uv_24.x - 0.5) * tall_5), pixel_12, m_47);
                whole = _e98;
                break;
            }
            default: {
                vec3 _e107 = sky(uv_24, ((uv_24 - center_1) * vec2(tall_5, 1.0)), ((uv_24.x - 0.5) * tall_5), center_1, pixel_12, m_47);
                whole = _e107;
                break;
            }
        }
        vec3 _e108 = whole;
        return vec4(clamp(_e108, vec3(0.0), vec3(1.0)), 1.0);
    }
    switch(show) {
        case 0u: {
            vec3 _e119 = lamps(q_26, m_47);
            col_34 = _e119;
            break;
        }
        case 1u: {
            vec3 _e120 = aurora(uv_24, q_26, m_47);
            col_34 = _e120;
            break;
        }
        case 2u: {
            vec3 _e121 = rays(q_26, m_47);
            col_34 = _e121;
            break;
        }
        case 3u: {
            vec3 _e122 = stars(q_26, m_47);
            col_34 = _e122;
            break;
        }
        case 4u: {
            vec3 _e123 = drops(q_26, m_47);
            col_34 = _e123;
            break;
        }
        case 6u: {
            vec3 _e124 = waves(uv_24, q_26, x_27, m_47);
            col_34 = _e124;
            break;
        }
        case 7u: {
            vec3 _e125 = strings(uv_24, x_27, m_47);
            col_34 = _e125;
            break;
        }
        case 8u: {
            vec3 _e126 = silk(q_26, m_47);
            col_34 = _e126;
            break;
        }
        case 9u: {
            vec3 _e127 = ripples(q_26, m_47);
            col_34 = _e127;
            break;
        }
        case 10u: {
            vec3 _e128 = scope(uv_24, x_27, m_47);
            col_34 = _e128;
            break;
        }
        case 11u: {
            vec3 _e129 = ridges(uv_24, x_27, m_47);
            col_34 = _e129;
            break;
        }
        case 12u: {
            vec3 _e130 = neon(uv_24, x_27, m_47);
            col_34 = _e130;
            break;
        }
        case 13u: {
            vec3 _e131 = ocean(uv_24, x_27, m_47);
            col_34 = _e131;
            break;
        }
        case 14u: {
            vec3 _e132 = lava(q_26, m_47);
            col_34 = _e132;
            break;
        }
        case 15u: {
            vec3 _e133 = tunnel(q_26, m_47);
            col_34 = _e133;
            break;
        }
        case 16u: {
            vec3 _e134 = rain(uv_24, x_27, m_47);
            col_34 = _e134;
            break;
        }
        case 17u: {
            vec3 _e135 = fireflies(uv_24, x_27, m_47);
            col_34 = _e135;
            break;
        }
        case 18u: {
            vec3 _e136 = fire(uv_24, x_27, m_47);
            col_34 = _e136;
            break;
        }
        case 19u: {
            vec3 _e137 = honeycomb(q_26, m_47);
            col_34 = _e137;
            break;
        }
        case 20u: {
            vec3 _e138 = kaleidoscope(q_26, m_47);
            col_34 = _e138;
            break;
        }
        case 21u: {
            vec3 _e139 = smoke(q_26, m_47);
            col_34 = _e139;
            break;
        }
        case 22u: {
            vec3 _e140 = galaxy(q_26, m_47);
            col_34 = _e140;
            break;
        }
        case 23u: {
            vec3 _e141 = black_hole(q_26, m_47);
            col_34 = _e141;
            break;
        }
        case 24u: {
            vec3 _e152 = edges(vec2(x_27, ((uv_24.y - 0.5) / scale)), (vec2(wide_3, (1.0 / scale)) * 0.5), m_47);
            col_34 = _e152;
            break;
        }
        case 25u: {
            vec3 _e153 = ring(q_26, m_47);
            col_34 = _e153;
            break;
        }
        case 26u: {
            vec3 _e154 = foil(q_26, m_47);
            col_34 = _e154;
            break;
        }
        case 27u: {
            vec3 _e155 = flare(q_26, m_47);
            col_34 = _e155;
            break;
        }
        case 28u: {
            vec3 _e158 = beams(vec2(x_27, uv_24.y), m_47);
            col_34 = _e158;
            break;
        }
        default: {
            break;
        }
    }
    vec3 _e159 = col_34;
    col_34 = (_e159 * gain);
    vec3 _e161 = col_34;
    float _e163 = col_34.x;
    float _e165 = col_34.y;
    float _e167 = col_34.z;
    col_34 = (_e161 / vec3((1.0 + (0.55 * max(_e163, max(_e165, _e167))))));
    float grain_1 = (fract((52.982 * fract(dot(pixel_12, vec2(0.06711056, 0.00583715))))) - 0.5);
    vec3 _e186 = col_34;
    col_34 = max((_e186 + vec3((grain_1 / 255.0))), vec3(0.0));
    vec3 _e194 = col_34;
    float _e196 = col_34.x;
    float _e198 = col_34.y;
    float _e200 = col_34.z;
    return vec4(_e194, min(max(_e196, max(_e198, _e200)), 1.0));
}

void main() {
    vec2 uv = _vs2fs_location0;
    vec2 res = _vs2fs_location1;
    vec4 tint = _vs2fs_location2;
    vec4 other = _vs2fs_location3;
    vec4 freq = _vs2fs_location4;
    vec2 kind = _vs2fs_location5;
    Music m_48 = Music(tint.xyz, other.xyz, tint.w, freq.x, freq.y, freq.z, freq.w);
    vec4 _e21 = light(uint(kind.x), uv, res, vec2(0.5), 1.0, other.w, m_48, (uv * res));
    _fs2p_location0 = (_e21 * kind.y);
    return;
}
