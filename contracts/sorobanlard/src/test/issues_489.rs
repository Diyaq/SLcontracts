// ============================================================
// REFUND DEBITS INSTRUCTOR EARNINGS, LEAVING OTHERS UNTOUCHED (#489)
// ============================================================
//
// `process_refund(approved = true)` takes the instructor's share of the
// enrollment back out of that course's instructor's earnings, and nothing
// else: other instructors, other courses and other students stay as they were.

use super::*;

const PRICE: i128 = 1_000_000_000;

/// The instructor's share of `PRICE` after the 20% platform fee in `setup`.
const INSTRUCTOR_SHARE: i128 = PRICE - PRICE * 20 / 100;

fn fund(env: &Env, token_id: &Address) -> Address {
    let student = Address::generate(env);
    token::StellarAssetClient::new(env, token_id).mint(&student, &100_000_000_000);
    student
}

// ── success path ─────────────────────────────────────────────────────────────

/// An approved refund removes exactly the instructor's share from their
/// earnings and total earnings, and pays the student the full price.
#[test]
fn test_489_approved_refund_debits_instructor_share_and_pays_student() {
    let (env, contract_id, token_id, admin, _sec_admin, treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);
    let token_client = token::Client::new(&env, &token_id);

    let course_id = String::from_str(&env, "COURSE-489-A");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-A",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE
    );
    assert_eq!(
        client.get_instructor_total_earnings(&instructor),
        INSTRUCTOR_SHARE
    );

    let student_before = token_client.balance(&student);
    client.request_refund(&student, &course_id);
    client.process_refund(&admin, &student, &course_id, &true);

    assert_eq!(client.get_instructor_earnings(&instructor, &token_id), 0);
    assert_eq!(client.get_instructor_total_earnings(&instructor), 0);
    assert_eq!(
        token_client.balance(&student) - student_before,
        PRICE,
        "student gets back the instructor share and the platform share"
    );
    assert_eq!(
        token_client.balance(&treasury),
        0,
        "the platform share is returned from the treasury"
    );
    assert!(!client.is_enrolled(&student, &course_id));
}

// ── unauthorized / invalid callers ───────────────────────────────────────────

/// Only an admin can approve a refund; a student cannot approve their own
/// refund, and the instructor's earnings are not touched.
#[test]
fn test_489_non_admin_cannot_approve_refund_and_earnings_are_kept() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_id = String::from_str(&env, "COURSE-489-B");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-B",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.request_refund(&student, &course_id);

    let res = client.try_process_refund(&student, &student, &course_id, &true);
    assert!(res.is_err(), "a non-admin must not approve a refund");

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE
    );
    assert_eq!(
        client.get_instructor_total_earnings(&instructor),
        INSTRUCTOR_SHARE
    );
    assert!(client.is_enrolled(&student, &course_id));
    assert_eq!(
        client
            .get_refund_request(&student, &course_id)
            .unwrap()
            .status,
        RefundStatus::Pending
    );
}

/// A refund can only be processed once. A second approval must not debit the
/// instructor a second time.
#[test]
fn test_489_second_approval_does_not_debit_instructor_twice() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_id = String::from_str(&env, "COURSE-489-C");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-C",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.request_refund(&student, &course_id);
    client.process_refund(&admin, &student, &course_id, &true);

    let res = client.try_process_refund(&admin, &student, &course_id, &true);
    assert!(res.is_err(), "an already-processed refund must be rejected");

    assert_eq!(client.get_instructor_earnings(&instructor, &token_id), 0);
    assert_eq!(client.get_instructor_total_earnings(&instructor), 0);
}

/// A refund that was never requested cannot be approved, and nobody's
/// earnings change as a result.
#[test]
fn test_489_approval_without_request_leaves_earnings_unchanged() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_id = String::from_str(&env, "COURSE-489-D");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-D",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);

    let res = client.try_process_refund(&admin, &student, &course_id, &true);
    assert!(res.is_err(), "no request means nothing to approve");

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE
    );
    assert!(client.is_enrolled(&student, &course_id));
}

// ── state changes and boundary values ───────────────────────────────────────

/// A rejected refund is a no-op for the instructor's earnings.
#[test]
fn test_489_rejected_refund_does_not_debit_instructor() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_id = String::from_str(&env, "COURSE-489-E");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-E",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.request_refund(&student, &course_id);
    client.process_refund(&admin, &student, &course_id, &false);

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE
    );
    assert_eq!(
        client.get_instructor_total_earnings(&instructor),
        INSTRUCTOR_SHARE
    );
    assert!(client.is_enrolled(&student, &course_id));
    assert_eq!(
        client
            .get_refund_request(&student, &course_id)
            .unwrap()
            .status,
        RefundStatus::Rejected
    );
}

/// When the same instructor has two courses, refunding one debits only that
/// course's share; the other course's share remains owed to them.
#[test]
fn test_489_refund_debits_only_the_refunded_course_for_same_instructor() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_a = String::from_str(&env, "COURSE-489-F1");
    let course_b = String::from_str(&env, "COURSE-489-F2");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-F1",
        PRICE,
    );
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-F2",
        PRICE,
    );
    let student_a = fund(&env, &token_id);
    let student_b = fund(&env, &token_id);
    client.enroll(&student_a, &course_a);
    client.enroll(&student_b, &course_b);
    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE * 2
    );

    client.request_refund(&student_a, &course_a);
    client.process_refund(&admin, &student_a, &course_a, &true);

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE,
        "only the refunded course's share is debited"
    );
    assert_eq!(
        client.get_instructor_total_earnings(&instructor),
        INSTRUCTOR_SHARE
    );
    assert!(
        client.is_enrolled(&student_b, &course_b),
        "the other student's enrollment is untouched"
    );
}

/// Unrelated instructors keep their earnings and totals when a refund is
/// processed for a different instructor's course.
#[test]
fn test_489_refund_does_not_change_unrelated_instructor() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let other_instructor = Address::generate(&env);

    let course_id = String::from_str(&env, "COURSE-489-G1");
    let other_course_id = String::from_str(&env, "COURSE-489-G2");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-G1",
        PRICE,
    );
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &other_instructor,
        "COURSE-489-G2",
        PRICE,
    );
    let student = fund(&env, &token_id);
    let other_student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.enroll(&other_student, &other_course_id);

    client.request_refund(&student, &course_id);
    client.process_refund(&admin, &student, &course_id, &true);

    assert_eq!(client.get_instructor_earnings(&instructor, &token_id), 0);
    assert_eq!(client.get_instructor_total_earnings(&instructor), 0);

    assert_eq!(
        client.get_instructor_earnings(&other_instructor, &token_id),
        INSTRUCTOR_SHARE,
        "the unrelated instructor's earnings must not change"
    );
    assert_eq!(
        client.get_instructor_total_earnings(&other_instructor),
        INSTRUCTOR_SHARE,
        "the unrelated instructor's total must not change"
    );
    assert!(
        client.is_enrolled(&other_student, &other_course_id),
        "the unrelated enrollment must still be active"
    );
    assert_eq!(
        client
            .get_course(&other_course_id)
            .unwrap()
            .active_enrollments,
        1
    );
}

/// If the instructor has already withdrawn the share, the refund cannot
/// debit it. The refund fails and nothing is moved.
#[test]
fn test_489_refund_fails_when_instructor_already_withdrew_share() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);
    let token_client = token::Client::new(&env, &token_id);

    let course_id = String::from_str(&env, "COURSE-489-H");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-H",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.request_refund(&student, &course_id);

    client.withdraw_earnings(&instructor, &token_id, &INSTRUCTOR_SHARE);
    assert_eq!(client.get_instructor_earnings(&instructor, &token_id), 0);

    let student_before = token_client.balance(&student);
    let res = client.try_process_refund(&admin, &student, &course_id, &true);
    assert!(res.is_err(), "refund must not debit money already paid out");

    assert_eq!(client.get_instructor_earnings(&instructor, &token_id), 0);
    assert_eq!(token_client.balance(&student), student_before);
    assert!(client.is_enrolled(&student, &course_id));
    assert_eq!(
        client
            .get_refund_request(&student, &course_id)
            .unwrap()
            .status,
        RefundStatus::Pending
    );
}

/// Boundary: one stroop short of the share is not enough. The refund fails
/// and the remaining balance is unchanged.
#[test]
fn test_489_refund_fails_one_stroop_short_of_instructor_share() {
    let (env, contract_id, token_id, admin, _sec_admin, _treasury, instructor) = setup();
    let client = SorobanLardContractClient::new(&env, &contract_id);

    let course_id = String::from_str(&env, "COURSE-489-I");
    register_and_approve_course(
        &env,
        &client,
        &token_id,
        &admin,
        &instructor,
        "COURSE-489-I",
        PRICE,
    );
    let student = fund(&env, &token_id);
    client.enroll(&student, &course_id);
    client.request_refund(&student, &course_id);

    client.withdraw_earnings(&instructor, &token_id, &1);

    let res = client.try_process_refund(&admin, &student, &course_id, &true);
    assert!(res.is_err());

    assert_eq!(
        client.get_instructor_earnings(&instructor, &token_id),
        INSTRUCTOR_SHARE - 1
    );
    assert_eq!(
        client.get_instructor_total_earnings(&instructor),
        INSTRUCTOR_SHARE
    );
    assert!(client.is_enrolled(&student, &course_id));
}
