use serde_json::{json, Value};

pub const DEFAULT_TOKEN: &str = "e2e_tok_valid_001";
pub const DEFAULT_CHUNK_PATH: &str = "/_next/static/chunks/app/page-a1b2c3d4e5f60708.js";

pub fn default_user_profile() -> Value {
    json!({
        "username": "student_e2e",
        "uid": "uid_001",
        "first_name": "Ada",
        "last_name": "Lovelace",
        "email": "ada@newtonschool.co",
        "phone": "+919999999999",
        "batch": "2024-CS-AI",
        "role": "STUDENT"
    })
}

/// Default applied courses fixture:
/// - `prog-non-parent`: `is_parent_admin_unit_course: false` (must be ignored by quiz discovery!)
/// - `prog-btech-26`: `is_parent_admin_unit_course: true`, containing inactive Sem 1 + active Sem 2
///   with 4 learning units: PSP Lecture, PSP Lab, Mathematics-I, Robotics Lab (standalone practical).
pub fn default_applied_courses() -> Value {
    json!([
        {
            "hash": "prog-non-parent",
            "title": "Orientation Archive",
            "unit_type": "PROGRAM",
            "user_status": 1,
            "user_status_text": "ACTIVE",
            "children_courses": {
                "is_parent_admin_unit_course": false,
                "admin_unit_courses": [
                    {
                        "hash": "sem-old",
                        "title": "Old Semester",
                        "short_display_name": "Old Sem",
                        "is_active_admin_unit_course": false,
                        "learning_unit_courses": [
                            {
                                "hash": "lu-hidden",
                                "title": "Hidden Orientation",
                                "short_display_name": "Hidden"
                            }
                        ]
                    }
                ],
                "learning_unit_courses": []
            }
        },
        {
            "hash": "prog-btech-26",
            "title": "NST B.Tech 2026",
            "unit_type": "ADMIN",
            "user_status": 1,
            "user_status_text": "ACTIVE",
            "children_courses": {
                "is_parent_admin_unit_course": true,
                "admin_unit_courses": [
                    {
                        "hash": "sem-1-inactive",
                        "title": "Semester 1",
                        "short_display_name": "Sem 1",
                        "is_active_admin_unit_course": false,
                        "learning_unit_courses": [
                            {
                                "hash": "lu-sem1-old",
                                "title": "Intro to Computing",
                                "short_display_name": "Intro"
                            }
                        ]
                    },
                    {
                        "hash": "sem-2-active",
                        "title": "Semester 2 (Spring 2026)",
                        "short_display_name": "Sem 2",
                        "is_active_admin_unit_course": true,
                        "learning_unit_courses": [
                            {
                                "hash": "lu-psp-lec",
                                "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming - D",
                                "short_display_name": "Problem Solving and Programming - D"
                            },
                            {
                                "hash": "lu-psp-lab",
                                "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming Lab - D",
                                "short_display_name": "Problem Solving and Programming Lab - D"
                            },
                            {
                                "hash": "lu-maths",
                                "title": "Newton School of Technology'26 (RU) - Mathematics-I",
                                "short_display_name": "Mathematics-I"
                            },
                            {
                                "hash": "lu-sai",
                                "title": "Newton School of Technology'26 (RU) - System & AI Essentials - B",
                                "short_display_name": "System & AI Essentials - B"
                            },
                            {
                                "hash": "lu-robo-lab",
                                "title": "Robotics Lab",
                                "short_display_name": "Robotics Lab"
                            }
                        ]
                    }
                ],
                "learning_unit_courses": [
                    {
                        "hash": "lu-maths",
                        "title": "Newton School of Technology'26 (RU) - Mathematics-I",
                        "short_display_name": "Mathematics-I"
                    }
                ]
            }
        }
    ])
}

pub fn default_learning_courses_sem2() -> Value {
    json!([
        {
            "hash": "lu-psp-lec",
            "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming - D",
            "short_display_name": "Problem Solving and Programming - D"
        },
        {
            "hash": "lu-psp-lab",
            "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming Lab - D",
            "short_display_name": "Problem Solving and Programming Lab - D"
        },
        {
            "hash": "lu-maths",
            "title": "Newton School of Technology'26 (RU) - Mathematics-I",
            "short_display_name": "Mathematics-I"
        },
        {
            "hash": "lu-sai",
            "title": "Newton School of Technology'26 (RU) - System & AI Essentials - B",
            "short_display_name": "System & AI Essentials - B"
        },
        {
            "hash": "lu-robo-lab",
            "title": "Robotics Lab",
            "short_display_name": "Robotics Lab"
        }
    ])
}

pub fn default_lectures_for_unit(unit_hash: &str) -> Value {
    match unit_hash {
        "lu-psp-lec" => json!([
            {
                "hash": "lec-psp-1",
                "title": "Conditionals and Loops",
                "start_timestamp": "2026-10-01T09:00:00Z",
                "end_timestamp": "2026-10-01T10:00:00Z",
                "attended": true,
                "attendance_waived": false,
                "course": {
                    "hash": "lu-psp-lec",
                    "title": "Problem Solving and Programming - D",
                    "short_display_name": "Problem Solving and Programming - D"
                },
                "topics": [{"title": "Loops", "slug": "loops"}, {"title": "1D Arrays", "slug": "1d-arrays"}]
            },
            {
                "hash": "lec-psp-2",
                "title": "Binary Search Trees",
                "start_timestamp": "2026-11-18T09:00:00Z",
                "end_timestamp": "2026-11-18T10:00:00Z",
                "attended": false,
                "attendance_waived": true,
                "topics": [{"title": "Trees", "slug": "trees"}]
            },
            {
                "hash": "lec-psp-3",
                "title": "Recursion & Backtracking",
                "start_timestamp": "2026-11-20T09:00:00Z",
                "end_timestamp": "2026-11-20T10:00:00Z",
                "attended": false,
                "attendance_waived": false,
                "topics": [{"title": "Recursion", "slug": "recursion"}]
            }
        ]),
        "lu-psp-lab" => json!([
            {
                "hash": "lec-lab-1",
                "title": "Pointers Lab",
                "start_timestamp": "2026-11-19T14:00:00Z",
                "end_timestamp": "2026-11-19T16:00:00Z",
                "attended": false,
                "attendance_waived": false,
                "topics": [{"title": "Pointers", "slug": "pointers"}]
            }
        ]),
        _ => json!([
            {
                "hash": format!("lec-{}-1", unit_hash),
                "title": "Core Lecture 1",
                "start_timestamp": "2026-10-05T09:00:00Z",
                "end_timestamp": "2026-10-05T10:00:00Z",
                "attended": true,
                "attendance_waived": false,
                "topics": [{"title": "Foundations", "slug": "foundations"}]
            }
        ]),
    }
}

pub fn default_assignments() -> Value {
    json!({
        "count": 2,
        "next": null,
        "previous": null,
        "results": [
            {
                "hash": "assign_01",
                "title": "Week 3 Lab",
                "course": {
                    "hash": "lu-psp-lec",
                    "title": "Problem Solving and Programming - D",
                    "short_display_name": "Problem Solving and Programming - D"
                },
                "start_timestamp": 1730000000,
                "end_timestamp": 1790000000,
                "assignment_questions": [
                    {
                        "hash": "q_01",
                        "question_title": "Sum of Primes",
                        "difficulty_type": 1,
                        "topics": ["Loops", "1D Arrays"],
                        "attempt_status": 1,
                        "earned_points": 0,
                        "earnable_points": 100,
                        "deadline": "2099-12-31T23:59:59Z"
                    }
                ]
            },
            {
                "hash": "assign_02",
                "title": "Week 2 Practice",
                "course": {
                    "hash": "lu-maths",
                    "title": "Mathematics-I",
                    "short_display_name": "Mathematics-I"
                },
                "start_timestamp": 1729000000,
                "end_timestamp": 1790000000,
                "assignment_questions": [
                    {
                        "hash": "q_02",
                        "question_title": "Matrix Trace",
                        "difficulty_type": 2,
                        "topics": ["Matrices"],
                        "attempt_status": 3,
                        "earned_points": 100,
                        "earnable_points": 100,
                        "deadline": "2099-12-31T23:59:59Z"
                    }
                ]
            }
        ]
    })
}

pub fn default_coding_playground(pg_hash: &str) -> Value {
    json!({
        "hash": pg_hash,
        "title": "Sum of Primes",
        "language_id": 71,
        "language_text": "Python (3.13.1)",
        "last_saved_at": 1730000100,
        "source_code": "def solve():\n    n = int(input())\n    print(n)\n\nif __name__ == '__main__':\n    solve()\n",
        "standard_input": "",
        "scratchpad_content": "",
        "assignment_question": {
            "hash": "q_01",
            "question_title": "Sum of Primes",
            "question_text": "<p>Given <strong>N</strong>, print sum of primes up to N.</p>",
            "input": "Single integer N",
            "output": "Single integer",
            "example": "<b>Input</b>\n7\n<b>Output</b>\n17",
            "constraints": "1 <= N <= 10^5",
            "difficulty_type": 1,
            "max_marks": 100,
            "assignment_question_language_mappings": [
                {
                    "hash": "lm1",
                    "language_id": 71,
                    "language_text": "Python (3.13.1)",
                    "cpu_time_limit": 2.0,
                    "memory_limit": 256000,
                    "pre_function_code": "",
                    "function_code": "def solve():\n    pass",
                    "post_function_code": ""
                },
                {
                    "hash": "lm2",
                    "language_id": 54,
                    "language_text": "C++ (GCC 9.2.0)",
                    "cpu_time_limit": 1.0,
                    "memory_limit": 256000,
                    "pre_function_code": "",
                    "function_code": "",
                    "post_function_code": ""
                }
            ],
            "assignment_question_test_case_mappings": [
                {
                    "hash": "tc1",
                    "title": "Sample 1",
                    "input": "7",
                    "output": "17",
                    "hidden": false
                }
            ]
        },
        "coding_playground_submissions": [
            {
                "hash": "sub_prev",
                "all_test_cases_passing": true,
                "wrong_submission": false,
                "current_status": 3,
                "compilation_error": false,
                "number_of_test_cases_passing": 2,
                "created_at": 1730000050,
                "language_text": "Python (3.13.1)"
            }
        ]
    })
}

pub fn default_assessments_sem2() -> Value {
    json!({
        "count": 4,
        "results": [
            {
                "hash": "quiz-not-started",
                "title": "PSP Quiz 1: Loops & Conditionals",
                "course": {
                    "hash": "lu-psp-lec",
                    "title": "Newton School of Technology'26 (RU) - Problem Solving and Programming - D",
                    "short_display_name": "Problem Solving and Programming - D"
                },
                "start_timestamp": "2026-11-01T00:00:00Z",
                "end_timestamp": "2099-12-31T23:59:59Z",
                "earnable_xp": {
                    "is_xp_enabled": true,
                    "earnable_points": 100,
                    "earned_points": 0,
                    "deadline": "2099-12-31T23:59:59Z"
                },
                "course_user_assessment_mapping": null,
                "topics": ["Loops"],
                "total_questions": 4,
                "max_marks": 100
            },
            {
                "hash": "quiz-past-deadline",
                "title": "PSP Lab Quiz: Pointers",
                "course": {
                    "hash": "lu-psp-lab",
                    "title": "Problem Solving and Programming Lab - D",
                    "short_display_name": "Problem Solving and Programming Lab - D"
                },
                "end_timestamp": "2025-01-01T00:00:00Z",
                "earnable_xp": {
                    "is_xp_enabled": true,
                    "earnable_points": 51,
                    "earned_points": 0,
                    "deadline": "2025-01-01T00:00:00Z"
                },
                "course_user_assessment_mapping": {
                    "hash": "map-2",
                    "completed": false,
                    "marks": 0.0,
                    "total_question_count": 3,
                    "attempted_question_count": 1
                },
                "topics": ["Pointers"],
                "total_questions": 3,
                "max_marks": 51
            },
            {
                "hash": "quiz-already-submitted",
                "title": "Completed Quiz",
                "course": {
                    "hash": "lu-maths",
                    "title": "Mathematics-I",
                    "short_display_name": "Mathematics-I"
                },
                "earnable_xp": {
                    "is_xp_enabled": true,
                    "earnable_points": 40,
                    "deadline": "2099-01-01T00:00:00Z"
                },
                "course_user_assessment_mapping": {
                    "hash": "map-3",
                    "completed": true,
                    "marks": 40.0,
                    "total_question_count": 2,
                    "attempted_question_count": 2
                },
                "total_questions": 2
            },
            {
                "hash": "quiz-zero-placeholder",
                "title": "Empty Placeholder Quiz",
                "course": {
                    "hash": "lu-maths",
                    "title": "Mathematics-I",
                    "short_display_name": "Mathematics-I"
                },
                "course_user_assessment_mapping": null,
                "total_questions": 0
            }
        ]
    })
}

pub fn default_quiz_questions_4tier() -> Value {
    json!({
        "hash": "attempt-sess-1",
        "title": "PSP Quiz 1: Loops & Conditionals",
        "questions": [
            {
                "hash": "live-resp-q1",
                "value": null,
                "marked_choice": null,
                "input_puzzle_answer": null,
                "input_answer": null,
                "multiple_choice_question": {
                    "hash": "mcq-tier1-exact",
                    "question_text": "<p>Tier 1 &amp; Shuffled Options: What is binary search complexity?</p>",
                    "question_type": 1,
                    "choice_A_text": "<p>O(log N)</p>",
                    "choice_B_text": "<p>O(1)</p>",
                    "choice_C_text": "<p>O(N)</p>",
                    "choice_D_text": "<p>O(N^2)</p>"
                }
            },
            {
                "hash": "qhash-tier2-match",
                "value": null,
                "multiple_choice_question": {
                    "hash": "mcq-unmatched-new",
                    "question_text": "<p>Tier 2: Which keyword exits a loop?</p>",
                    "question_type": 1,
                    "choice_A_text": "continue",
                    "choice_B_text": "break",
                    "choice_C_text": "pass",
                    "choice_D_text": "return"
                }
            },
            {
                "hash": "live-resp-q3",
                "value": null,
                "multiple_choice_question": {
                    "hash": "mcq-unknown-3",
                    "question_text": "<p>Tier 3: Which data structure uses <strong>FIFO</strong>&nbsp;ordering in standard algorithms?</p>",
                    "question_type": 1,
                    "choice_A_text": "Stack",
                    "choice_B_text": "Heap",
                    "choice_C_text": "Queue",
                    "choice_D_text": "Tree"
                }
            },
            {
                "hash": "live-resp-q4",
                "value": null,
                "question_text": "<p>Tier 4 Index &amp; Type 2 Puzzle: Short?</p>",
                "question_type": 2
            }
        ]
    })
}

pub fn default_supabase_quizzes() -> Vec<Value> {
    vec![json!({
        "assessment_hash": "quiz-not-started",
        "course_hash": "lu-psp-lec",
        "title": "PSP Quiz 1: Loops & Conditionals",
        "total_questions": 4,
        "has_answers_revealed": true,
        "questions": [
            {
                "mcqHash": "mcq-other-3",
                "questionHash": "db-q3",
                "questionText": "Tier 3: Which data structure uses <strong>FIFO</strong> ordering in standard algorithms?",
                "questionType": 1,
                "correctChoiceLetter": "C",
                "options": [
                    { "id": "A", "text": "Stack" },
                    { "id": "B", "text": "Heap" },
                    { "id": "C", "text": "Queue" },
                    { "id": "D", "text": "Tree" }
                ]
            },
            {
                "mcqHash": "mcq-tier1-exact",
                "questionHash": "db-q1",
                "questionText": "What is binary search complexity?",
                "questionType": 1,
                "marks": 25.0,
                "correctChoice": 3,
                "correctChoiceLetter": "C",
                "correctExplanation": "Binary search halves the search space each step.",
                "options": [
                    { "id": "A", "text": "O(1)" },
                    { "id": "B", "text": "O(N)" },
                    { "id": "C", "text": "O(log N)" },
                    { "id": "D", "text": "O(N^2)" }
                ]
            },
            {
                "mcqHash": "mcq-other-2",
                "questionHash": "qhash-tier2-match",
                "questionText": "Different wording",
                "questionType": 1,
                "correctChoice": 2,
                "correctChoiceLetter": "B",
                "options": [
                    { "id": "A", "text": "continue" },
                    { "id": "B", "text": "break" }
                ]
            },
            {
                "mcqHash": null,
                "questionHash": "db-q4",
                "questionText": "Short?",
                "questionType": 2,
                "correctPuzzleAnswer": "42",
                "options": []
            }
        ]
    })]
}

pub fn default_mess_html() -> String {
    format!(
        r#"<!doctype html>
<html>
  <head>
    <script src="{}" defer></script>
  </head>
  <body><div id="__next">RU Mess</div></body>
</html>"#,
        DEFAULT_CHUNK_PATH
    )
}

pub fn default_mess_chunk_js() -> String {
    r#"(self.webpackChunk_N_E=self.webpackChunk_N_E||[]).push([[931],{100:function(e,t,n){"use strict";const j={Monday:{breakfast:["Mix Fruit","Kanda Poha","Hot Milk","Cold Milk (D)","Tea (D)","Bread/Butter/Jam"],lunch:["Curd","Green Salad","Arhar Dal Tarka","Matar Paneer","Steamed Rice","Chapati","Semiya Kheer"],snacks:["Mix Pasta in Red Creamy Sauce","Hot Coffee","Tea (D)"],dinner:["Cucumber Salad","Punjabi Tamatar Dal","Gobi Aloo Adraki","Rice","Chapati"]},Tuesday:{breakfast:["Banana","Masala Oats","Kulcha","Matar","Tea (D)"],lunch:["Curd","Kadhi Pakora","Jeera Rice","Chapati"],snacks:["Mix Veg Pakora","Ketchup","Tea (D)"],dinner:["Green Salad","Rajma Jammu Style","Ghee Rice","Chapati","Ice Cream"]},Wednesday:{breakfast:["Watermelon","Cornflakes","Veg Uttapam","Sambar & Peanut Chutney","Hot Milk (D)"],lunch:["Curd","Veg Kofta Curry","Steamed Rice","Chapati"],snacks:["Aloo Tikki Ragada Chaat","Chutney","Cold Coffee"],dinner:["Cucumber Salad","Dal Makhni","Tofu Manchurian","Chapati"]},Thursday:{breakfast:["Mix Fruit","Chocos","Pav","Missal with Farsan","Coffee Powder"],lunch:["Curd","Laccha Onion","Matar Paneer","Rice","Chapati"],snacks:["Jhal Muri","Tea (D)"],dinner:["Pickle Onion","Chole Masale","Plain Rice","Chapati","Kesari Halwa"]},Friday:{breakfast:["Banana","Masala Oats","Ajwaini Poori","Bhandare Aloo","Cold Milk (D)"],lunch:["Mix Veg Raita","Veg Biriyani","Garlic Chutney","Mirch Ka Salan","Ice Cream"],snacks:["Samosa","Ketchup","Cold Coffee"],dinner:["Green Salad","Aloo Matar","Kadai Veg","Jeera Rice","Chapati"]},Saturday:{breakfast:["Watermelon","Muesli","Dal Paratha","Palak Chana Curry","Tea (D)"],lunch:["Curd","Chole Masale","Gobi Capsicum Sukha","Dhania Rice","Chapati"],snacks:["Paneer Puff","Ketchup","Tea (D)"],dinner:["Cucumber Salad","Paneer Kadai","Ghee Rice","Chapati","Moti Chur Ladoo"]},Sunday:{breakfast:["Mix Fruit","Pan Cake","Pyaz Paratha","Curd & Pickle","Tea (D)"],lunch:["Curd","Green Salad","Dal Makhni","Sambar","Roti","Brownie"],snacks:["Aloo Bonda","Chutney","Cold Coffee"],dinner:["Green Salad","Veg Kofta Curry","Steamed Rice","Chapati"]}};console.log(j)}}]);"#.to_string()
}

pub fn default_github_releases() -> Value {
    json!([
        {
            "tag_name": "v1.5.0",
            "name": "v1.5.0",
            "html_url": "https://github.com/suwupnil/newton-enhancer/releases/tag/v1.5.0",
            "published_at": "2026-11-28T00:00:00Z"
        }
    ])
}
