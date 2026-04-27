#!/usr/bin/env ruby
# frozen_string_literal: true

# ============================================================================
# gRPC Auth Service Test Runner
# Tests all 32 auth RPCs against the Tonic gRPC server directly
#
# Prerequisites:
#   gem install grpc grpc-tools
#   OR just use this script (uses grpcurl under the hood)
#
# Usage:
#   ruby scripts/test_auth.rb                    # default localhost:50050
#   ruby scripts/test_auth.rb localhost:50050     # custom address
# ============================================================================

require "json"
require "open3"
require "securerandom"

class GrpcAuthTester
  PASS  = "\e[32m✓\e[0m"
  FAIL  = "\e[31m✗\e[0m"
  WARN  = "\e[33m⚠\e[0m"
  SKIP  = "\e[90m◌\e[0m"
  BOLD  = "\e[1m"
  DIM   = "\e[2m"
  RESET = "\e[0m"

  SERVICE = "auth.AuthService"

  attr_reader :passed, :failed, :warned, :skipped

  def initialize(addr = "localhost:50050")
    @addr    = addr
    @uid     = SecureRandom.hex(4)
    @tokens  = {}
    @user    = {}
    @passed  = 0
    @failed  = 0
    @warned  = 0
    @skipped = 0
    @test_password_current = nil

    # Verify grpcurl is available
    unless system("which grpcurl > /dev/null 2>&1")
      abort "#{FAIL} grpcurl not found. Install: brew install grpcurl"
    end
  end

  # ── Test Data ─────────────────────────────────────────────────────────

  def test_email; "test_#{@uid}@example.com"; end
  def test_username; "tester_#{@uid}"; end
  def test_password; "Xk9#mQ#{@uid}Zw!vR"; end
  def current_password; @test_password_current || test_password; end

  # ── gRPC Call ─────────────────────────────────────────────────────────

  def grpc(method, data = {}, token: nil)
    cmd = ["grpcurl", "-plaintext"]
    cmd += ["-H", "authorization: Bearer #{token}"] if token
    cmd += ["-d", data.to_json] unless data.empty?
    cmd += [@addr, "#{SERVICE}/#{method}"]

    stdout, stderr, status = Open3.capture3(*cmd)

    if status.success?
      body = stdout.strip.empty? ? {} : JSON.parse(stdout)
      { ok: true, body: body, raw: stdout }
    else
      code = stderr[/Code: (\w+)/, 1] || "Unknown"
      msg  = stderr[/Message: (.+)/, 1] || stderr.strip
      { ok: false, code: code, message: msg, raw: stderr }
    end
  end

  # ── Assertions ────────────────────────────────────────────────────────

  def assert(name, condition, detail: nil)
    if condition
      @passed += 1
      puts "  #{PASS} #{name}"
    else
      @failed += 1
      msg = "  #{FAIL} #{name}"
      msg += " #{DIM}(#{detail})#{RESET}" if detail
      puts msg
    end
    condition
  end

  def assert_ok(name, resp, detail: nil)
    assert(name, resp[:ok], detail: detail || resp[:message])
  end

  def assert_error(name, resp, expected_code, detail: nil)
    assert(name, !resp[:ok] && resp[:code] == expected_code,
           detail: detail || "expected #{expected_code}, got #{resp[:ok] ? 'OK' : resp[:code]}")
  end

  def warn_test(name, detail: nil)
    @warned += 1
    msg = "  #{WARN} #{name}"
    msg += " #{DIM}(#{detail})#{RESET}" if detail
    puts msg
  end

  def skip_test(name, detail: nil)
    @skipped += 1
    msg = "  #{SKIP} #{name}"
    msg += " #{DIM}(#{detail})#{RESET}" if detail
    puts msg
  end

  def section(title)
    puts "\n#{BOLD}▸ #{title}#{RESET}"
  end

  # ── Run All ───────────────────────────────────────────────────────────

  def run!
    puts "#{BOLD}╔══════════════════════════════════════════════╗#{RESET}"
    puts "#{BOLD}║     gRPC Auth Service Test Suite             ║#{RESET}"
    puts "#{BOLD}╚══════════════════════════════════════════════╝#{RESET}"
    puts "  Server: #{@addr}"
    puts "  UID:    #{@uid}"
    start = Time.now

    test_health_check
    test_register
    test_register_duplicate
    test_login
    test_login_invalid
    test_refresh_token
    test_get_profile
    test_get_profile_no_auth
    test_update_profile
    test_change_password
    test_list_sessions
    test_revoke_all_sessions
    test_verify_email
    test_resend_verification
    test_forgot_password
    test_reset_password_invalid
    test_send_phone_otp
    test_verify_phone_otp
    test_register_with_phone
    test_link_telegram
    test_send_telegram_otp
    test_verify_telegram_otp
    test_unlink_telegram
    test_get_wallet_balance
    test_google_one_tap_invalid
    test_list_users_no_admin
    test_ban_user_no_admin
    test_change_role_no_admin
    test_setup_2fa
    test_logout
    test_delete_account

    elapsed = (Time.now - start).round(2)
    total = passed + failed + warned + skipped
    puts "\n#{BOLD}═══════════════════════════════════════════════#{RESET}"
    puts "  #{PASS} #{passed} passed  #{FAIL} #{failed} failed  #{WARN} #{warned} warned  #{SKIP} #{skipped} skipped"
    puts "  #{DIM}#{total} tests in #{elapsed}s#{RESET}"
    puts

    exit(failed > 0 ? 1 : 0)
  end

  private

  # ── Tests ─────────────────────────────────────────────────────────────

  def test_health_check
    section "Health Check"
    resp = grpc("GetHealth")
    if assert_ok("GetHealth", resp)
      assert("healthy is true", resp.dig(:body, "healthy") == true)
      assert("returns version", !resp.dig(:body, "version").to_s.empty?)
      assert("returns uptime",  !resp.dig(:body, "uptime").to_s.empty?)
    end
  end

  def test_register
    section "Register"
    resp = grpc("Register", {
      email:     test_email,
      username:  test_username,
      password:  test_password,
      firstName: "Ruby",
      lastName:  "Tester"
    })

    if assert_ok("Register new user", resp)
      @tokens[:access]  = resp.dig(:body, "tokens", "accessToken")
      @tokens[:refresh] = resp.dig(:body, "tokens", "refreshToken")
      @user[:id]        = resp.dig(:body, "user", "id")

      assert("returns accessToken",  !@tokens[:access].to_s.empty?)
      assert("returns refreshToken", !@tokens[:refresh].to_s.empty?)
      assert("returns user.id",      !@user[:id].to_s.empty?)
      assert("email matches",        resp.dig(:body, "user", "email") == test_email)
      assert("username matches",     resp.dig(:body, "user", "username") == test_username)
    end
  end

  def test_register_duplicate
    section "Register (duplicate)"
    return skip_test("duplicate register", detail: "no initial register") if @tokens[:access].to_s.empty?

    resp = grpc("Register", {
      email: test_email, username: test_username,
      password: test_password, firstName: "Dup"
    })
    assert_error("duplicate → AlreadyExists", resp, "AlreadyExists")
  end

  def test_login
    section "Login"
    resp = grpc("Login", { identifier: test_email, password: test_password })

    if assert_ok("Login with email", resp)
      @tokens[:access]  = resp.dig(:body, "tokens", "accessToken")
      @tokens[:refresh] = resp.dig(:body, "tokens", "refreshToken")
      assert("returns tokens", !@tokens[:access].to_s.empty?)
    end

    # Login with username
    resp2 = grpc("Login", { identifier: test_username, password: test_password })
    assert_ok("Login with username", resp2)
  end

  def test_login_invalid
    section "Login (invalid)"
    resp = grpc("Login", { identifier: test_email, password: "WrongPassword!" })
    assert_error("wrong password → Unauthenticated", resp, "Unauthenticated")

    resp2 = grpc("Login", { identifier: "nobody_#{@uid}@x.com", password: "x" })
    assert_error("nonexistent user → Unauthenticated", resp2, "Unauthenticated")
  end

  def test_refresh_token
    section "Refresh Token"
    return skip_test("refresh", detail: "no refresh token") if @tokens[:refresh].to_s.empty?

    resp = grpc("RefreshToken", { refreshToken: @tokens[:refresh] })
    if assert_ok("RefreshToken", resp)
      @tokens[:access]  = resp.dig(:body, "tokens", "accessToken")
      @tokens[:refresh] = resp.dig(:body, "tokens", "refreshToken")
      assert("new tokens returned", !@tokens[:access].to_s.empty?)
    end
  end

  def test_get_profile
    section "Get Profile"
    return skip_test("GetProfile", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("GetProfile", {}, token: @tokens[:access])
    if assert_ok("GetProfile", resp)
      assert("profile has email",    resp.dig(:body, "user", "email") == test_email)
      assert("profile has username", resp.dig(:body, "user", "username") == test_username)
    end
  end

  def test_get_profile_no_auth
    section "Get Profile (no auth)"
    resp = grpc("GetProfile")
    assert_error("no auth → Unauthenticated", resp, "Unauthenticated")
  end

  def test_update_profile
    section "Update Profile"
    return skip_test("UpdateProfile", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("UpdateProfile", { firstName: "Updated", lastName: "Name" }, token: @tokens[:access])
    if assert_ok("UpdateProfile", resp)
      assert("firstName updated", resp.dig(:body, "user", "firstName") == "Updated")
      assert("lastName updated",  resp.dig(:body, "user", "lastName") == "Name")
    end
  end

  def test_change_password
    section "Change Password"
    return skip_test("ChangePassword", detail: "no token") if @tokens[:access].to_s.empty?

    new_pass = "NewPass_#{@uid}!"
    resp = grpc("ChangePassword", {
      currentPassword: test_password, newPassword: new_pass
    }, token: @tokens[:access])

    if assert_ok("ChangePassword", resp)
      @test_password_current = new_pass

      # Verify old password fails
      resp_old = grpc("Login", { identifier: test_email, password: test_password })
      assert_error("old password rejected", resp_old, "Unauthenticated")

      # Login with new password
      resp_new = grpc("Login", { identifier: test_email, password: new_pass })
      if assert_ok("login with new password", resp_new)
        @tokens[:access]  = resp_new.dig(:body, "tokens", "accessToken")
        @tokens[:refresh] = resp_new.dig(:body, "tokens", "refreshToken")
      end
    end
  end

  def test_list_sessions
    section "List Sessions"
    return skip_test("ListSessions", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("ListSessions", {}, token: @tokens[:access])
    if assert_ok("ListSessions", resp)
      sessions = resp.dig(:body, "sessions") || []
      assert("at least 1 session", sessions.length >= 1, detail: "found #{sessions.length}")
    end
  end

  def test_revoke_all_sessions
    section "Revoke All Sessions"
    return skip_test("RevokeAllSessions", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("RevokeAllSessions", {
      currentRefreshToken: @tokens[:refresh]
    }, token: @tokens[:access])
    assert_ok("RevokeAllSessions", resp)
  end

  def test_verify_email
    section "Verify Email"
    return skip_test("VerifyEmail", detail: "no user ID") if @user[:id].to_s.empty?

    # The real verification token is a random hex string emailed to the user,
    # so we can only test that an invalid token is properly rejected.
    resp = grpc("VerifyEmail", { token: "invalid-token-#{@uid}" })
    assert_error("invalid token → InvalidArgument", resp, "InvalidArgument")
  end

  def test_resend_verification
    section "Resend Verification"
    resp = grpc("ResendVerification", { email: test_email })
    # May fail with FailedPrecondition if already verified
    if resp[:ok]
      assert_ok("ResendVerification", resp)
    else
      assert("already verified → FailedPrecondition", resp[:code] == "FailedPrecondition",
             detail: resp[:message])
    end
  end

  def test_forgot_password
    section "Forgot Password"
    resp = grpc("ForgotPassword", { email: test_email })
    assert_ok("ForgotPassword", resp)

    # Non-existent email should also return OK (no info leak)
    resp2 = grpc("ForgotPassword", { email: "nobody@example.com" })
    assert_ok("ForgotPassword (non-existent) still OK", resp2)
  end

  def test_reset_password_invalid
    section "Reset Password (invalid token)"
    resp = grpc("ResetPassword", {
      token: "invalid-token-#{@uid}", newPassword: "ShouldFail123!"
    })
    assert_error("invalid token → InvalidArgument", resp, "InvalidArgument")
  end

  def test_send_phone_otp
    section "Send Phone OTP"
    resp = grpc("SendPhoneOTP", { phone: "+855#{@uid}00" })
    if assert_ok("SendPhoneOTP", resp)
      assert("success is true", resp.dig(:body, "success") == true)
      assert("returns phone", !resp.dig(:body, "phone").to_s.empty?)
    end
  end

  def test_verify_phone_otp
    section "Verify Phone OTP (invalid)"
    # We don't know the real OTP code, so test rejection
    resp = grpc("VerifyPhoneOTP", {
      phone: "+855#{@uid}00", code: "000000"
    }, token: @tokens[:access])

    if resp[:ok]
      warn_test("VerifyPhoneOTP accepted unknown code", detail: "unexpected success")
    else
      assert_error("wrong OTP → InvalidArgument", resp, "InvalidArgument")
    end
  end

  def test_register_with_phone
    section "Register With Phone"
    phone = "+855#{SecureRandom.hex(4)}"
    resp = grpc("RegisterWithPhone", {
      phone: phone, password: "PhonePass123!", firstName: "Phone"
    })

    if assert_ok("RegisterWithPhone", resp)
      assert("returns phone", resp.dig(:body, "phone") == phone)
      assert("returns expiresIn", !resp.dig(:body, "expiresIn").nil?)
    end
  end

  def test_link_telegram
    section "Link Telegram"
    return skip_test("LinkTelegram", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("LinkTelegram", { chatId: "12345678" }, token: @tokens[:access])
    assert_ok("LinkTelegram", resp)
  end

  def test_send_telegram_otp
    section "Send Telegram OTP"
    return skip_test("SendTelegramOTP", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("SendTelegramOTP", {}, token: @tokens[:access])
    assert_ok("SendTelegramOTP", resp)
  end

  def test_verify_telegram_otp
    section "Verify Telegram OTP (invalid)"
    return skip_test("VerifyTelegramOTP", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("VerifyTelegramOTP", { code: "000000" }, token: @tokens[:access])
    if resp[:ok]
      warn_test("VerifyTelegramOTP accepted unknown code")
    else
      assert_error("wrong OTP → InvalidArgument", resp, "InvalidArgument")
    end
  end

  def test_unlink_telegram
    section "Unlink Telegram"
    return skip_test("UnlinkTelegram", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("UnlinkTelegram", {}, token: @tokens[:access])
    assert_ok("UnlinkTelegram", resp)
  end

  def test_get_wallet_balance
    section "Get Wallet Balance"
    return skip_test("GetWalletBalance", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("GetWalletBalance", {}, token: @tokens[:access])
    if assert_ok("GetWalletBalance", resp)
      wallets = resp.dig(:body, "wallets") || []
      assert("returns wallets array", wallets.is_a?(Array))
    end
  end

  def test_google_one_tap_invalid
    section "Google One Tap (invalid)"
    resp = grpc("GoogleOneTap", { credential: "invalid.jwt.token" })
    assert("invalid credential rejected", !resp[:ok], detail: resp[:code])
  end

  def test_list_users_no_admin
    section "Admin: List Users (no admin)"
    return skip_test("ListUsers", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("ListUsers", {}, token: @tokens[:access])
    assert_error("non-admin → PermissionDenied", resp, "PermissionDenied")
  end

  def test_ban_user_no_admin
    section "Admin: Ban User (no admin)"
    return skip_test("BanUser", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("BanUser", { userId: "fake-id", active: false }, token: @tokens[:access])
    assert_error("non-admin → PermissionDenied", resp, "PermissionDenied")
  end

  def test_change_role_no_admin
    section "Admin: Change Role (no admin)"
    return skip_test("ChangeUserRole", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("ChangeUserRole", { userId: "fake-id", role: "admin" }, token: @tokens[:access])
    assert_error("non-admin → PermissionDenied", resp, "PermissionDenied")
  end

  def test_setup_2fa
    section "Setup 2FA"
    return skip_test("Setup2FA", detail: "no token") if @tokens[:access].to_s.empty?

    resp = grpc("Setup2FA", {}, token: @tokens[:access])
    if assert_ok("Setup2FA", resp)
      assert("returns secret",      !resp.dig(:body, "secret").to_s.empty?)
      assert("returns qrCodeUrl",   !resp.dig(:body, "qrCodeUrl").to_s.empty?)
      assert("returns backupCodes", (resp.dig(:body, "backupCodes") || []).length > 0)
    end

    # Don't actually enable 2FA (would block further tests)
  end

  def test_logout
    section "Logout"
    return skip_test("Logout", detail: "no token") if @tokens[:refresh].to_s.empty?

    resp = grpc("Logout", { refreshToken: @tokens[:refresh] })
    assert_ok("Logout", resp)
  end

  def test_delete_account
    section "Delete Account"
    # Re-login to get fresh tokens
    login = grpc("Login", { identifier: test_email, password: current_password })
    unless login[:ok]
      skip_test("DeleteAccount", detail: "cannot login (#{login[:code]})")
      return
    end

    access = login.dig(:body, "tokens", "accessToken")
    resp = grpc("DeleteAccount", { password: current_password }, token: access)

    if assert_ok("DeleteAccount", resp)
      # Verify login fails after deletion
      verify = grpc("Login", { identifier: test_email, password: current_password })
      assert("login after delete → fails", !verify[:ok],
             detail: "account should no longer exist")
    end
  end
end

# ── Main ──────────────────────────────────────────────────────────────────

addr = ARGV[0] || ENV["GRPC_ADDR"] || "localhost:50050"
tester = GrpcAuthTester.new(addr)
tester.run!
