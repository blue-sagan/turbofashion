use serde::{Deserialize,Serialize};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::password_hash::SaltString;
use sha2::{Digest, Sha256};
use wasm_bindgen::JsValue;
use uuid::Uuid;
use worker::*;
#[derive(Clone,Serialize,Deserialize)] struct User{id:String,email:String,role:String}
#[derive(Deserialize)] struct BootstrapInput{email:String,password:String}
#[derive(Deserialize)] struct StaffInput{email:String,password:String,role:String}
#[derive(Deserialize)] struct VerifyInput{token:String}
#[derive(Deserialize)] struct ForgotInput{email:String}
#[derive(Deserialize)] struct ResetInput{token:String,new_password:String}
#[derive(Deserialize)] struct LoginInput{email:String,password:String}
#[derive(Deserialize)] struct LoginRow{id:String,email:String,role:String,password_hash:String}
#[derive(Deserialize)] struct ProductInput{name:String,category:String,sku:String,size:Option<String>,colour:Option<String>,price_minor:i64,quantity:i64,description:Option<String>}
#[derive(Deserialize)] struct ProductEdit{variant_id:String,name:String,category:String,sku:String,size:Option<String>,colour:Option<String>,price_minor:i64,description:Option<String>}
#[derive(Deserialize)] struct VariantInput{sku:String,size:Option<String>,colour:Option<String>,price_minor:i64,quantity:i64,low_stock_threshold:i64}
#[derive(Deserialize)] struct Movement{variant_id:String,quantity_delta:i64,reason:String}
#[derive(Deserialize)] struct Sale{ idempotency_key:String,payment_method:String,discount_minor:i64,customer_name:Option<String>,customer_email:Option<String>,customer_phone:Option<String>,items:Vec<Line> }
#[derive(Deserialize)] struct Line{variant_id:String,quantity:i64}
fn reply<T:Serialize>(v:&T,status:u16)->Result<Response>{Ok(Response::from_json(v)?.with_status(status))}
fn error(s:&str,status:u16)->Result<Response>{reply(&serde_json::json!({"error":s}),status)}
fn token_hash(token:&str)->String{hex::encode(Sha256::digest(token.as_bytes()))}
fn jn(value:i64)->JsValue{JsValue::from_f64(value as f64)}
fn password_hash(password:&str)->Result<String>{
 let salt=SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(|e|Error::RustError(e.to_string()))?;
 Argon2::default().hash_password(password.as_bytes(),&salt).map(|h|h.to_string()).map_err(|e|Error::RustError(e.to_string()))
}
async fn send_email(env:&Env,to:&str,subject:&str,html:&str)->Result<bool>{
 let key=env.secret("RESEND_API_KEY")?.to_string();
 let from=env.var("EMAIL_FROM")?.to_string();
 let body=serde_json::json!({"from":from,"to":[to],"subject":subject,"html":html}).to_string();
 let headers=Headers::new();headers.set("Authorization",&format!("Bearer {}",key))?;headers.set("Content-Type","application/json")?;
 let mut init=RequestInit::new();init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body)));
 let request=Request::new_with_init("https://api.resend.com/emails",&init)?;
 let response=Fetch::Request(request).send().await?;
 Ok((200..300).contains(&response.status_code()))
}
async fn issue_email_token(db:&D1Database,user_id:&str,email:&str,purpose:&str,env:&Env)->Result<bool>{
 let raw=format!("{}{}",Uuid::new_v4().simple(),Uuid::new_v4().simple());
 let hash=token_hash(&raw);let id=Uuid::new_v4().to_string();
 db.prepare("INSERT INTO email_tokens(id,user_id,token_hash,purpose,expires_at) VALUES(?1,?2,?3,?4,datetime('now','+1 day'))")
  .bind(&[id.into(),user_id.to_string().into(),hash.into(),purpose.to_string().into()])?.run().await?;
 let base=env.var("PUBLIC_BASE_URL")?.to_string().trim_end_matches('/').to_string();
 let page=if purpose=="verify"{"verify.html"}else{"reset-password.html"};
 let url=format!("{}/app/{}?token={}",base,page,raw);
 let subject=if purpose=="verify"{"Verify your TURBO FASHIONS account"}else{"Reset your TURBO FASHIONS password"};
 let html=format!("<p>Use the secure link below. It expires in 24 hours and can only be used once.</p><p><a href=\"{}\">Continue securely</a></p><p>If you did not request this, ignore this email.</p>",url);
 send_email(env,email,subject,&html).await
}
fn same_origin(req:&Request)->bool{let Ok(url)=req.url() else{return false};let port=url.port().map(|p|format!(":{}",p)).unwrap_or_default();let expected=format!("{}://{}{}",url.scheme(),url.host_str().unwrap_or(""),port);req.headers().get("Origin").ok().flatten().as_deref()==Some(expected.as_str())}
async fn ai_answer(env:&Env,question:&str,context:&str)->Result<Option<String>>{
 let Ok(api_key)=env.secret("AI_API_KEY") else{return Ok(None)};
 let Ok(model)=env.var("AI_MODEL") else{return Ok(None)};
 let provider=env.var("AI_PROVIDER").map(|v|v.to_string()).unwrap_or_else(|_|"workers_ai".to_string());
 let (url,gateway)=if provider=="workers_ai"{
  let Ok(account)=env.var("CF_ACCOUNT_ID") else{return Ok(None)};
  let gateway=env.var("AI_GATEWAY_ID").map(|v|v.to_string()).unwrap_or_else(|_|"default".to_string());
  (format!("https://api.cloudflare.com/client/v4/accounts/{}/ai/v1/chat/completions",account.to_string()),Some(gateway))
 }else{
  let Ok(url)=env.var("AI_PROVIDER_URL") else{return Ok(None)};
  (url.to_string(),None)
 };
 let system=format!("You are the TURBO FASHIONS store assistant. Answer only from the supplied store context. Do not invent stock, sales, prices, dates, or customer facts. If the context does not contain an answer, say so. Respect the user's permissions. Store context JSON: {}",context);
 let body=serde_json::json!({"model":model.to_string(),"messages":[{"role":"system","content":system},{"role":"user","content":question}],"temperature":0.2,"max_tokens":600,"stream":false}).to_string();
 let headers=Headers::new();headers.set("Authorization",&format!("Bearer {}",api_key.to_string()))?;headers.set("Content-Type","application/json")?;
 if let Some(gateway_id)=gateway{headers.set("cf-aig-gateway-id",&gateway_id)?}
 let mut init=RequestInit::new();init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body)));
 let request=Request::new_with_init(&url,&init)?;
 let mut response=Fetch::Request(request).send().await?;
 if !(200..300).contains(&response.status_code()){return Ok(None)}
 let data=response.json::<serde_json::Value>().await?;
 Ok(data["choices"][0]["message"]["content"].as_str().map(str::to_owned))
}
fn cookie_value(req:&Request,name:&str)->Option<String>{req.headers().get("Cookie").ok().flatten()?.split(';').map(str::trim).find_map(|p|{let(k,v)=p.split_once('=')?;(k==name).then(||v.to_string())})}
fn cookie(req:&Request)->Option<String>{cookie_value(req,"tf_session")}
fn oauth_redirect(location:&str,cookie_value:&str)->Result<Response>{let mut r=Response::ok("")?.with_status(302);r.headers_mut().set("Location",location)?;r.headers_mut().append("Set-Cookie",cookie_value)?;r.headers_mut().append("Set-Cookie","tf_google_state=; Path=/api/auth/google; HttpOnly; Secure; SameSite=Lax; Max-Age=0")?;Ok(r)}
fn form_encode(value:&str)->String{let mut out=String::new();for b in value.bytes(){if b.is_ascii_alphanumeric()||b"-_.~".contains(&b){out.push(b as char)}else{out.push_str(&format!("%{:02X}",b))}}out}
async fn auth(req:&Request,env:&Env)->Result<Option<User>>{
 let Some(token)=cookie(req) else{return Ok(None)};let hashed=token_hash(&token);
 let db=env.d1("DB")?;
 db.prepare("SELECT u.id,u.email,u.role FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.expires_at>datetime('now') AND u.active=1 AND u.verified_at IS NOT NULL")
 .bind(&[hashed.into()])?.first::<User>(None).await
}
#[event(fetch)]
pub async fn main(mut req:Request,env:Env,_ctx:Context)->Result<Response>{
 let path=req.path();let method=req.method();
 if method==Method::Post||method==Method::Patch {if !same_origin(&req){return error("Cross-origin request rejected",403)}}
 if path=="/api/health"{return reply(&serde_json::json!({"ok":true,"service":"turbo-fashions"}),200)}
 if !path.starts_with("/api/"){return Response::error("Not found",404)}
 if path=="/api/auth/bootstrap" && method==Method::Post {
  let supplied=req.headers().get("X-Bootstrap-Token")?.unwrap_or_default();
  let expected=env.secret("BOOTSTRAP_TOKEN")?.to_string();
  if expected.len()<32||supplied!=expected{return error("Invalid bootstrap authorization",403)}
  let db=env.d1("DB")?;
  let input:BootstrapInput=req.json().await?;
  let email=input.email.trim().to_lowercase();
  if !email.contains('@')||input.password.len()<12||input.password.len()>128{return error("Use a valid email and a password of at least 12 characters",400)}
  let id=Uuid::new_v4().to_string();let hash=password_hash(&input.password)?;
  if db.batch(vec![
   db.prepare("INSERT INTO bootstrap_claim(id) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM users)"),
   db.prepare("INSERT INTO users(id,email,password_hash,role) SELECT ?1,?2,?3,'admin' WHERE EXISTS (SELECT 1 FROM bootstrap_claim WHERE id=1)")
    .bind(&[id.clone().into(),email.clone().into(),hash.into()])?
  ]).await.is_err(){return error("Initial administrator is already configured",409)}
  let created=db.prepare("SELECT id FROM users WHERE id=?1").bind(&[id.clone().into()])?.first::<serde_json::Value>(None).await?;
  if created.is_none(){return error("Initial administrator is already configured",409)}
  if !matches!(issue_email_token(&db,&id,&email,"verify",&env).await,Ok(true)) {
   db.prepare("DELETE FROM email_tokens WHERE user_id=?1").bind(&[id.clone().into()])?.run().await?;
   db.prepare("DELETE FROM users WHERE id=?1").bind(&[id.clone().into()])?.run().await?;
   db.prepare("DELETE FROM bootstrap_claim WHERE id=1").run().await?;
   return error("Verification email could not be sent; check email configuration",502)
  }
  return reply(&serde_json::json!({"ok":true,"message":"Administrator created. Check your email to verify the account."}),201)
 }
 if path=="/api/auth/verify" && method==Method::Post {
  let input:VerifyInput=req.json().await?;let hash=token_hash(&input.token);
  let db=env.d1("DB")?;
  let token=db.prepare("SELECT id,user_id FROM email_tokens WHERE token_hash=?1 AND purpose='verify' AND consumed_at IS NULL AND expires_at>datetime('now')")
   .bind(&[hash.into()])?.first::<serde_json::Value>(None).await?;
  let Some(token)=token else{return error("Verification link is invalid or expired",400)};
  let uid=token["user_id"].as_str().unwrap_or("").to_string();let tid=token["id"].as_str().unwrap_or("").to_string();
  db.batch(vec![
   db.prepare("UPDATE users SET verified_at=CURRENT_TIMESTAMP WHERE id=?1").bind(&[uid.clone().into()])?,
   db.prepare("UPDATE email_tokens SET consumed_at=CURRENT_TIMESTAMP WHERE id=?1").bind(&[tid.into()])?
  ]).await?;
  return reply(&serde_json::json!({"ok":true,"message":"Email verified. You can now sign in."}),200)
 }
 if path=="/api/auth/forgot-password" && method==Method::Post {
  let input:ForgotInput=req.json().await?;let email=input.email.trim().to_lowercase();let db=env.d1("DB")?;
  if let Some(user)=db.prepare("SELECT id,email FROM users WHERE email=?1 COLLATE NOCASE AND active=1 AND verified_at IS NOT NULL").bind(&[email.into()])?.first::<serde_json::Value>(None).await? {
   let uid=user["id"].as_str().unwrap_or("").to_string();let address=user["email"].as_str().unwrap_or("").to_string();
   let _=issue_email_token(&db,&uid,&address,"reset",&env).await;
  }
  return reply(&serde_json::json!({"ok":true,"message":"If the account exists, password recovery instructions have been sent."}),200)
 }
 if path=="/api/auth/reset-password" && method==Method::Post {
  let input:ResetInput=req.json().await?;
  if input.new_password.len()<12||input.new_password.len()>128{return error("Password must be at least 12 characters",400)}
  let hash=token_hash(&input.token);let db=env.d1("DB")?;
  let token=db.prepare("SELECT id,user_id FROM email_tokens WHERE token_hash=?1 AND purpose='reset' AND consumed_at IS NULL AND expires_at>datetime('now')")
   .bind(&[hash.into()])?.first::<serde_json::Value>(None).await?;
  let Some(token)=token else{return error("Password reset link is invalid or expired",400)};
  let uid=token["user_id"].as_str().unwrap_or("").to_string();let tid=token["id"].as_str().unwrap_or("").to_string();
  let password=password_hash(&input.new_password)?;
  db.batch(vec![
   db.prepare("UPDATE users SET password_hash=?1 WHERE id=?2").bind(&[password.into(),uid.clone().into()])?,
   db.prepare("UPDATE email_tokens SET consumed_at=CURRENT_TIMESTAMP WHERE user_id=?1 AND purpose='reset' AND consumed_at IS NULL").bind(&[uid.clone().into()])?,
   db.prepare("DELETE FROM sessions WHERE user_id=?1").bind(&[uid.into()])?
  ]).await?;
  return reply(&serde_json::json!({"ok":true,"message":"Password reset. Sign in with your new password."}),200)
 }
 if path=="/api/auth/google" && method==Method::Get {
  let client=env.secret("GOOGLE_CLIENT_ID")?.to_string();
  let base=env.var("PUBLIC_BASE_URL")?.to_string().trim_end_matches('/').to_string();
  let redirect=format!("{}/api/auth/google/callback",base);
  let state=Uuid::new_v4().simple().to_string();
  let url=format!("https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={}&prompt=select_account",client,redirect,state);
  return oauth_redirect(&url,&format!("tf_google_state={}; Path=/api/auth/google; HttpOnly; Secure; SameSite=Lax; Max-Age=600",state))
 }
 if path=="/api/auth/google/callback" && method==Method::Get {
  let url=req.url()?;
  let state=url.query_pairs().find(|(k,_)|k=="state").map(|(_,v)|v.to_string()).unwrap_or_default();
  let code=url.query_pairs().find(|(k,_)|k=="code").map(|(_,v)|v.to_string()).unwrap_or_default();
  let expected=cookie_value(&req,"tf_google_state").unwrap_or_default();
  if state.is_empty()||code.is_empty()||state!=expected{return error("Google sign-in could not be verified. Please try again.",400)}
  let client=env.secret("GOOGLE_CLIENT_ID")?.to_string();
  let secret=env.secret("GOOGLE_CLIENT_SECRET")?.to_string();
  let base=env.var("PUBLIC_BASE_URL")?.to_string().trim_end_matches('/').to_string();
  let redirect=format!("{}/api/auth/google/callback",base);
  let body=format!("code={}&client_id={}&client_secret={}&redirect_uri={}&grant_type=authorization_code",form_encode(&code),form_encode(&client),form_encode(&secret),form_encode(&redirect));
  let headers=Headers::new();headers.set("Content-Type","application/x-www-form-urlencoded")?;
  let mut init=RequestInit::new();init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body)));
  let token_request=Request::new_with_init("https://oauth2.googleapis.com/token",&init)?;
  let mut token_response=Fetch::Request(token_request).send().await?;
  if !(200..300).contains(&token_response.status_code()){return error("Google sign-in failed. Please try again.",401)}
  let token_data=token_response.json::<serde_json::Value>().await?;
  let access=token_data["access_token"].as_str().unwrap_or("");
  if access.is_empty(){return error("Google did not return an access token.",401)}
  let user_headers=Headers::new();user_headers.set("Authorization",&format!("Bearer {}",access))?;
  let mut user_init=RequestInit::new();user_init.with_method(Method::Get).with_headers(user_headers);
  let user_request=Request::new_with_init("https://www.googleapis.com/oauth2/v3/userinfo",&user_init)?;
  let mut user_response=Fetch::Request(user_request).send().await?;
  if !(200..300).contains(&user_response.status_code()){return error("Unable to verify your Google account.",401)}
  let profile=user_response.json::<serde_json::Value>().await?;
  let email=profile["email"].as_str().unwrap_or("").trim().to_lowercase();
  let verified=profile["email_verified"].as_bool().unwrap_or(false);
  if !verified||email.is_empty(){return error("Use a Google account with a verified email address.",403)}
  let db=env.d1("DB")?;
  let record=db.prepare("SELECT id,email,role FROM users WHERE email=?1 COLLATE NOCASE AND active=1 AND verified_at IS NOT NULL")
   .bind(&[email.into()])?.first::<User>(None).await?;
  let Some(record)=record else{return error("This Google email is not registered for TURBO FASHIONS staff access. Ask an administrator to create your account first.",403)};
  let raw=format!("{}{}",Uuid::new_v4().simple(),Uuid::new_v4().simple());
  let hash=token_hash(&raw);let sid=Uuid::new_v4().to_string();
  db.prepare("INSERT INTO sessions(id,user_id,token_hash,expires_at) VALUES(?1,?2,?3,datetime('now','+7 days'))")
   .bind(&[sid.into(),record.id.into(),hash.into()])?.run().await?;
  return oauth_redirect(&format!("{}/app/",base),&format!("tf_session={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=604800",raw))
 }
 if path=="/api/auth/login" && method==Method::Post {
  let input:LoginInput=req.json().await?;
  if input.email.trim().is_empty() || input.password.is_empty() || input.password.len()>256 {return error("Invalid email or password",401)}
  let db=env.d1("DB")?;
  let record=db.prepare("SELECT id,email,role,password_hash FROM users WHERE email=?1 COLLATE NOCASE AND active=1 AND verified_at IS NOT NULL")
   .bind(&[input.email.trim().to_lowercase().into()])?.first::<LoginRow>(None).await?;
  let Some(record)=record else{return error("Invalid email or password",401)};
  let Ok(parsed)=PasswordHash::new(&record.password_hash) else{return error("Invalid email or password",401)};
  if Argon2::default().verify_password(input.password.as_bytes(),&parsed).is_err(){return error("Invalid email or password",401)}
  let raw= format!("{}{}",Uuid::new_v4().simple(),Uuid::new_v4().simple());
  let hash=token_hash(&raw);let sid=Uuid::new_v4().to_string();
  db.prepare("INSERT INTO sessions(id,user_id,token_hash,expires_at) VALUES(?1,?2,?3,datetime('now','+7 days'))")
   .bind(&[sid.into(),record.id.clone().into(),hash.into()])?.run().await?;
  let mut response=reply(&serde_json::json!({"user":{"id":record.id,"email":record.email,"role":record.role}}),200)?;
  response.headers_mut().set("Set-Cookie",&format!("tf_session={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=604800",raw))?;
  return Ok(response)
 }
 let user=match auth(&req,&env).await?{Some(u)=>u,None=>return error("Authentication required",401)};
 let db=env.d1("DB")?;
 if path=="/api/me"{return reply(&serde_json::json!({"user":user}),200)}
 if path=="/api/inventory/movements"&&method==Method::Post{
  if user.role!="admin"{return error("Administrator permission required",403)}
  let m:Movement=req.json().await?;if m.quantity_delta==0||m.reason.trim().is_empty(){return error("A non-zero quantity and reason are required",400)}
  let id=Uuid::new_v4().to_string();
  db.prepare("INSERT INTO inventory_movements(id,variant_id,quantity_delta,reason,actor_id,reference_type) VALUES(?1,?2,?3,?4,?5,'manual')")
   .bind(&[id.clone().into(),m.variant_id.into(),jn(m.quantity_delta),m.reason.into(),user.id.into()])?.run().await?;
  return reply(&serde_json::json!({"ok":true,"movement_id":id}),201)
 }
 if path=="/api/sales"&&method==Method::Post{
  let s:Sale=req.json().await?;
  if s.idempotency_key.trim().is_empty()||s.items.is_empty()||s.items.len()>100||s.discount_minor<0||!["cash","card","mobile_money","other"].contains(&s.payment_method.as_str()){return error("Invalid sale request",400)}
  if let Some(existing)=db.prepare("SELECT id,receipt_number,total_minor FROM sales WHERE idempotency_key=?1").bind(&[s.idempotency_key.clone().into()])?.first::<serde_json::Value>(None).await?{return reply(&existing,200)}
  let mut rows=Vec::new();let mut subtotal=0i64;
  for line in &s.items{
   if line.quantity<=0{return error("Quantity must be positive",400)}
   let Some(v)=db.prepare("SELECT v.id,v.sku,v.size,v.colour,v.price_minor,v.quantity,v.active,p.name FROM product_variants v JOIN products p ON p.id=v.product_id WHERE v.id=?1").bind(&[line.variant_id.clone().into()])?.first::<serde_json::Value>(None).await? else{return error("Variant not found",404)};
   let qty=v["quantity"].as_i64().unwrap_or(0);let price=v["price_minor"].as_i64().unwrap_or(-1);
   if v["active"].as_i64()!=Some(1)||line.quantity>qty{return error("Insufficient stock or inactive variant",409)}
   let Some(amount)=price.checked_mul(line.quantity) else{return error("Sale total overflow",400)};
   let Some(next)=subtotal.checked_add(amount) else{return error("Sale total overflow",400)};subtotal=next;
   rows.push((v,line.quantity,price,amount));
  }
  if s.discount_minor>subtotal{return error("Discount exceeds subtotal",400)}
  let id=Uuid::new_v4().to_string();let receipt=format!("TF-{}",Uuid::new_v4().simple());let total=subtotal-s.discount_minor;
  let customer_id=if s.customer_name.as_deref().unwrap_or("").trim().is_empty(){None}else{Some(Uuid::new_v4().to_string())};
  let mut batch=Vec::new();
  if let Some(cid)=customer_id.as_ref(){batch.push(db.prepare("INSERT INTO customers(id,name,email,phone) VALUES(?1,?2,?3,?4)").bind(&[cid.clone().into(),s.customer_name.clone().unwrap_or_default().into(),s.customer_email.clone().unwrap_or_default().into(),s.customer_phone.clone().unwrap_or_default().into()])?);}
  let customer_value=customer_id.as_ref().map(|v|JsValue::from_str(v)).unwrap_or(JsValue::NULL);
  batch.push(db.prepare("INSERT INTO sales(id,receipt_number,idempotency_key,customer_id,staff_id,subtotal_minor,discount_minor,total_minor,payment_method) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)").bind(&[id.clone().into(),receipt.clone().into(),s.idempotency_key.clone().into(),customer_value,user.id.clone().into(),jn(subtotal),jn(s.discount_minor),jn(total),s.payment_method.into()])?);
  for (v,qty,price,amount) in rows{
   let item=Uuid::new_v4().to_string();
   batch.push(db.prepare("INSERT INTO sale_items(id,sale_id,variant_id,product_name,sku,size,colour,quantity,unit_price_minor,discount_minor,line_total_minor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,0,?10)")
   .bind(&[item.into(),id.clone().into(),v["id"].as_str().unwrap_or("").to_string().into(),v["name"].as_str().unwrap_or("").to_string().into(),v["sku"].as_str().unwrap_or("").to_string().into(),v["size"].as_str().unwrap_or("").to_string().into(),v["colour"].as_str().unwrap_or("").to_string().into(),jn(qty),jn(price),jn(amount)])?);
  }
  // D1 batch is atomic. Trigger-generated inventory movements roll back with the sale on any failure.
  if let Err(batch_error)=db.batch(batch).await {
   if let Some(existing)=db.prepare("SELECT id,receipt_number,total_minor FROM sales WHERE idempotency_key=?1").bind(&[s.idempotency_key.clone().into()])?.first::<serde_json::Value>(None).await? {return reply(&existing,200)}
   if batch_error.to_string().contains("Insufficient stock"){return error("Insufficient stock to complete this sale",409)}
   return Err(batch_error)
  }
  return reply(&serde_json::json!({"id":id,"receipt_number":receipt,"total_minor":total}),201)
 }
 if path=="/api/admin/users" && method==Method::Post {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let input:StaffInput=req.json().await?;
  let email=input.email.trim().to_lowercase();
  if !email.contains('@')||input.password.len()<12||input.password.len()>128||!["staff","admin"].contains(&input.role.as_str()){return error("Invalid user details",400)}
  let id=Uuid::new_v4().to_string();let hash=password_hash(&input.password)?;
  db.prepare("INSERT INTO users(id,email,password_hash,role) VALUES(?1,?2,?3,?4)")
   .bind(&[id.clone().into(),email.clone().into(),hash.into(),input.role.into()])?.run().await?;
  if !matches!(issue_email_token(&db,&id,&email,"verify",&env).await,Ok(true)) {
   db.prepare("DELETE FROM email_tokens WHERE user_id=?1").bind(&[id.clone().into()])?.run().await?;
   db.prepare("DELETE FROM users WHERE id=?1").bind(&[id.into()])?.run().await?;
   return error("Verification email could not be sent; check email configuration",502)
  }
  return reply(&serde_json::json!({"ok":true,"message":"User created. Verification email sent."}),201)
 }
 if path.starts_with("/api/products/") && method==Method::Patch && !path.ends_with("/image") {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let product_id=path.split('/').nth(3).unwrap_or("");
  if product_id.is_empty(){return error("Product not found",404)}
  let p:ProductEdit=req.json().await?;
  if p.name.trim().is_empty()||p.category.trim().is_empty()||p.sku.trim().is_empty()||p.price_minor<0{return error("Invalid product details",400)}
  let statements=vec![
   db.prepare("INSERT INTO categories(id,name) VALUES(?1,?2) ON CONFLICT(name) DO NOTHING").bind(&[Uuid::new_v4().to_string().into(),p.category.trim().to_string().into()])?,
   db.prepare("UPDATE products SET name=?1,category_id=(SELECT id FROM categories WHERE name=?2),description=?3,updated_at=CURRENT_TIMESTAMP WHERE id=?4")
    .bind(&[p.name.trim().to_string().into(),p.category.trim().to_string().into(),p.description.unwrap_or_default().into(),product_id.to_string().into()])?,
   db.prepare("UPDATE product_variants SET sku=?1,size=?2,colour=?3,price_minor=?4 WHERE id=?5 AND product_id=?6")
    .bind(&[p.sku.trim().to_string().into(),p.size.unwrap_or_default().into(),p.colour.unwrap_or_default().into(),jn(p.price_minor),p.variant_id.into(),product_id.to_string().into()])?
  ];
  db.batch(statements).await?;
  return reply(&serde_json::json!({"ok":true}),200)
 }
 if path=="/api/dashboard"&&method==Method::Get {
  let sales=db.prepare("SELECT count(*) AS sales_count,COALESCE(sum(total_minor),0) AS revenue_minor FROM sales WHERE created_at>=datetime('now','+3 hours','start of day','-3 hours') AND created_at<datetime('now','+3 hours','start of day','+1 day','-3 hours')").first::<serde_json::Value>(None).await?.unwrap_or_default();
  let stock=db.prepare("SELECT COALESCE(sum(price_minor*quantity),0) AS stock_value_minor,sum(CASE WHEN quantity<=low_stock_threshold THEN 1 ELSE 0 END) AS low_stock_count FROM product_variants WHERE active=1").first::<serde_json::Value>(None).await?.unwrap_or_default();
  let low=db.prepare("SELECT p.name,v.sku,v.quantity,v.low_stock_threshold FROM product_variants v JOIN products p ON p.id=v.product_id WHERE v.active=1 AND v.quantity<=v.low_stock_threshold ORDER BY v.quantity ASC LIMIT 20").all().await?;
  let activity=db.prepare("SELECT p.name||' · '||m.reason AS description,m.created_at FROM inventory_movements m JOIN product_variants v ON v.id=m.variant_id JOIN products p ON p.id=v.product_id ORDER BY m.created_at DESC LIMIT 10").all().await?;
  return reply(&serde_json::json!({"sales_count":sales["sales_count"],"revenue_minor":sales["revenue_minor"],"stock_value_minor":stock["stock_value_minor"],"low_stock_count":stock["low_stock_count"],"low_stock":low.results::<serde_json::Value>()?,"recent_activity":activity.results::<serde_json::Value>()?}),200)
 }
 if path=="/api/products"&&method==Method::Post {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let p:ProductInput=req.json().await?;
  if p.name.trim().is_empty()||p.category.trim().is_empty()||p.sku.trim().is_empty()||p.price_minor<0||p.quantity<0{return error("Invalid product details",400)}
  let category_id=Uuid::new_v4().to_string();let product_id=Uuid::new_v4().to_string();let variant_id=Uuid::new_v4().to_string();
  let mut statements=vec![
   db.prepare("INSERT INTO categories(id,name) VALUES(?1,?2) ON CONFLICT(name) DO NOTHING").bind(&[category_id.clone().into(),p.category.trim().to_string().into()])?,
   db.prepare("INSERT INTO products(id,category_id,name,description) VALUES(?1,(SELECT id FROM categories WHERE name=?2),?3,?4)").bind(&[product_id.clone().into(),p.category.trim().to_string().into(),p.name.trim().to_string().into(),p.description.unwrap_or_default().into()])?,
   db.prepare("INSERT INTO product_variants(id,product_id,sku,size,colour,price_minor,quantity) VALUES(?1,?2,?3,?4,?5,?6,0)").bind(&[variant_id.clone().into(),product_id.clone().into(),p.sku.trim().to_string().into(),p.size.unwrap_or_default().into(),p.colour.unwrap_or_default().into(),jn(p.price_minor)])?
  ];
  if p.quantity>0 {statements.push(db.prepare("INSERT INTO inventory_movements(id,variant_id,quantity_delta,reason,actor_id,reference_type) VALUES(?1,?2,?3,'Opening stock',?4,'product_creation')").bind(&[Uuid::new_v4().to_string().into(),variant_id.clone().into(),jn(p.quantity),user.id.clone().into()])?);}
  db.batch(statements).await?;
  return reply(&serde_json::json!({"product_id":product_id,"variant_id":variant_id}),201)
 }
 if path.starts_with("/api/products/") && path.ends_with("/variants") && method==Method::Post {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let product_id=path.split('/').nth(3).unwrap_or("");
  if product_id.is_empty(){return error("Product not found",404)}
  let v:VariantInput=req.json().await?;
  if v.sku.trim().is_empty()||v.price_minor<0||v.quantity<0||v.low_stock_threshold<0{return error("Invalid variant details",400)}
  let variant_id=Uuid::new_v4().to_string();
  let mut statements=vec![db.prepare("INSERT INTO product_variants(id,product_id,sku,size,colour,price_minor,quantity,low_stock_threshold) VALUES(?1,?2,?3,?4,?5,?6,0,?7)")
   .bind(&[variant_id.clone().into(),product_id.to_string().into(),v.sku.trim().to_string().into(),v.size.unwrap_or_default().into(),v.colour.unwrap_or_default().into(),jn(v.price_minor),jn(v.low_stock_threshold)])?];
  if v.quantity>0{statements.push(db.prepare("INSERT INTO inventory_movements(id,variant_id,quantity_delta,reason,actor_id,reference_type) VALUES(?1,?2,?3,'Opening stock',?4,'variant_creation')")
   .bind(&[Uuid::new_v4().to_string().into(),variant_id.clone().into(),jn(v.quantity),user.id.clone().into()])?);}
  db.batch(statements).await?;
  return reply(&serde_json::json!({"variant_id":variant_id}),201)
 }
 if path.starts_with("/api/products/") && path.ends_with("/image") && method==Method::Post {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let product_id=path.split('/').nth(3).unwrap_or("");
  if product_id.is_empty(){return error("Product not found",404)}
  let form=req.form_data().await?;
  let Some(FormEntry::File(file))=form.get("image") else{return error("Choose an image file",400)};
  let bytes=file.bytes().await?;
  if bytes.is_empty()||bytes.len()>5*1024*1024{return error("Image must be between 1 byte and 5 MB",400)}
  let (ext,mime)=if bytes.starts_with(&[0xff,0xd8,0xff]){("jpg","image/jpeg")}
   else if bytes.starts_with(b"\x89PNG\r\n\x1a\n"){("png","image/png")}
   else if bytes.len()>12 && &bytes[0..4]==b"RIFF" && &bytes[8..12]==b"WEBP"{("webp","image/webp")}
   else{return error("Only valid JPEG, PNG and WebP images are accepted",415)};
  let key=format!("products/{}/{}.{}",product_id,Uuid::new_v4(),ext);
  let bucket=env.bucket("PRODUCT_IMAGES")?;
  bucket.put(key.clone(),bytes).execute().await?;
  db.prepare("UPDATE products SET image_key=?1,updated_at=CURRENT_TIMESTAMP WHERE id=?2")
   .bind(&[key.clone().into(),product_id.to_string().into()])?.run().await?;
  return reply(&serde_json::json!({"image_key":key,"image_url":format!("/api/images/{}",key),"content_type":mime}),200)
 }
 if path.starts_with("/api/images/") && method==Method::Get {
  let key=path.trim_start_matches("/api/images/");
  if key.is_empty()||key.len()>220||!key.chars().all(|ch|ch.is_ascii_alphanumeric()||"/.-_".contains(ch)){return error("Invalid image key",400)}
  let bucket=env.bucket("PRODUCT_IMAGES")?;
  let Some(object)=bucket.get(key.to_string()).execute().await? else{return error("Image not found",404)};
  let Some(body)=object.body() else{return error("Image body unavailable",404)};
  let bytes=body.bytes().await?;
  let mime=if key.ends_with(".jpg"){ "image/jpeg" } else if key.ends_with(".png"){ "image/png" } else if key.ends_with(".webp"){ "image/webp" } else { "application/octet-stream" };
  let mut response=Response::from_bytes(bytes)?;
  response.headers_mut().set("Content-Type",mime)?;
  response.headers_mut().set("Cache-Control","private, max-age=3600")?;
  response.headers_mut().set("X-Content-Type-Options","nosniff")?;
  return Ok(response)
 }
 if path=="/api/inventory/movements"&&method==Method::Get {
  let r=db.prepare("SELECT m.id,m.quantity_delta,m.reason,m.created_at,p.name AS product_name FROM inventory_movements m JOIN product_variants v ON v.id=m.variant_id JOIN products p ON p.id=v.product_id ORDER BY m.created_at DESC LIMIT 100").all().await?;
  return reply(&serde_json::json!({"movements":r.results::<serde_json::Value>()?}),200)
 }
 if path.starts_with("/api/sales/") && path.ends_with("/receipt") && method==Method::Get {
  let sale_id=path.split('/').nth(3).unwrap_or("");
  if sale_id.is_empty(){return error("Receipt not found",404)}
  let sale=db.prepare("SELECT s.id,s.receipt_number,s.total_minor,s.subtotal_minor,s.discount_minor,s.payment_method,s.currency,s.created_at,c.name AS customer_name,c.email AS customer_email,c.phone AS customer_phone FROM sales s LEFT JOIN customers c ON c.id=s.customer_id WHERE s.id=?1")
   .bind(&[sale_id.to_string().into()])?.first::<serde_json::Value>(None).await?;
  let Some(sale)=sale else{return error("Receipt not found",404)};
  let items=db.prepare("SELECT product_name,sku,size,colour,quantity,unit_price_minor,discount_minor,line_total_minor FROM sale_items WHERE sale_id=?1 ORDER BY rowid")
   .bind(&[sale_id.to_string().into()])?.all().await?;
  let store_name=env.var("STORE_NAME").map(|v|v.to_string()).unwrap_or_else(|_|"TURBO FASHIONS".to_string());
  let store_address=env.var("STORE_ADDRESS").map(|v|v.to_string()).unwrap_or_default();
  let store_phone=env.var("STORE_PHONE").map(|v|v.to_string()).unwrap_or_default();
  let store_email=env.var("STORE_EMAIL").map(|v|v.to_string()).unwrap_or_default();
  return reply(&serde_json::json!({"receipt":{"sale":sale,"items":items.results::<serde_json::Value>()?,"store":{"name":store_name,"address":store_address,"phone":store_phone,"email":store_email}}}),200)
 }
 if path=="/api/reports/sales" && method==Method::Get {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let url=req.url()?;
  let period=url.query_pairs().find(|(key,_)|key=="period").map(|(_,value)|value.to_string()).unwrap_or_else(||"day".to_string());
  let filter=match period.as_str(){
   "week"=>"strftime('%Y-%W',created_at,'+3 hours')=strftime('%Y-%W','now','+3 hours')",
   "month"=>"strftime('%Y-%m',created_at,'+3 hours')=strftime('%Y-%m','now','+3 hours')",
   _=>"date(created_at,'+3 hours')=date('now','+3 hours')"
  };
  let summary_sql=format!("SELECT count(*) AS sales_count,COALESCE(sum(total_minor),0) AS revenue_minor,COALESCE(sum(discount_minor),0) AS discount_minor,COALESCE((SELECT sum(quantity) FROM sale_items si JOIN sales sx ON sx.id=si.sale_id WHERE {}),0) AS units_sold FROM sales WHERE {}",filter,filter);
  let summary=db.prepare(summary_sql).first::<serde_json::Value>(None).await?.unwrap_or_default();
  let best_sql=format!("SELECT si.product_name,COALESCE(sum(si.quantity),0) AS quantity_sold,COALESCE(sum(si.line_total_minor),0) AS revenue_minor FROM sale_items si JOIN sales s ON s.id=si.sale_id WHERE {} GROUP BY si.product_name ORDER BY quantity_sold DESC LIMIT 10",filter);
  let best=db.prepare(best_sql).all().await?;
  return reply(&serde_json::json!({"period":period,"sales_count":summary["sales_count"],"revenue_minor":summary["revenue_minor"],"discount_minor":summary["discount_minor"],"units_sold":summary["units_sold"],"best_sellers":best.results::<serde_json::Value>()?}),200)
 }
 if path=="/api/reports/inventory" && method==Method::Get {
  if user.role!="admin"{return error("Administrator permission required",403)}
  let url=req.url()?;
  let period=url.query_pairs().find(|(key,_)|key=="period").map(|(_,value)|value.to_string()).unwrap_or_else(||"day".to_string());
  let filter=match period.as_str(){
   "week"=>"strftime('%Y-%W',created_at,'+3 hours')=strftime('%Y-%W','now','+3 hours')",
   "month"=>"strftime('%Y-%m',created_at,'+3 hours')=strftime('%Y-%m','now','+3 hours')",
   _=>"date(created_at,'+3 hours')=date('now','+3 hours')"
  };
  let summary_sql=format!("SELECT count(*) AS movement_count,COALESCE(sum(CASE WHEN quantity_delta>0 THEN quantity_delta ELSE 0 END),0) AS intake_units,COALESCE(sum(CASE WHEN quantity_delta<0 THEN -quantity_delta ELSE 0 END),0) AS outtake_units FROM inventory_movements WHERE {}",filter);
  let summary=db.prepare(summary_sql).first::<serde_json::Value>(None).await?.unwrap_or_default();
  let movement_sql=format!("SELECT p.name AS product_name,v.sku,m.quantity_delta,m.reason,m.created_at,u.email AS actor_email FROM inventory_movements m JOIN product_variants v ON v.id=m.variant_id JOIN products p ON p.id=v.product_id JOIN users u ON u.id=m.actor_id WHERE {} ORDER BY m.created_at DESC LIMIT 200",filter);
  let movements=db.prepare(movement_sql).all().await?;
  return reply(&serde_json::json!({"period":period,"movement_count":summary["movement_count"],"intake_units":summary["intake_units"],"outtake_units":summary["outtake_units"],"movements":movements.results::<serde_json::Value>()?}),200)
 }
 if path=="/api/ai/ask" && method==Method::Post {
  let body:serde_json::Value=req.json().await?;
  let question=body["question"].as_str().unwrap_or("").trim();
  if question.is_empty()||question.len()>1000{return error("Enter a question up to 1,000 characters",400)}
  let dashboard=db.prepare("SELECT (SELECT count(*) FROM sales WHERE date(created_at,'+3 hours')=date('now','+3 hours')) AS sales_today,(SELECT COALESCE(sum(total_minor),0) FROM sales WHERE date(created_at,'+3 hours')=date('now','+3 hours')) AS revenue_today_minor,(SELECT COALESCE(sum(quantity),0) FROM product_variants WHERE active=1) AS total_units,(SELECT count(*) FROM product_variants WHERE active=1 AND quantity<=low_stock_threshold) AS low_stock_variants").first::<serde_json::Value>(None).await?.unwrap_or_default();
  let low=db.prepare("SELECT p.name,v.sku,v.size,v.colour,v.quantity,v.low_stock_threshold FROM product_variants v JOIN products p ON p.id=v.product_id WHERE v.active=1 AND v.quantity<=v.low_stock_threshold ORDER BY v.quantity ASC LIMIT 25").all().await?;
  let best=db.prepare("SELECT si.product_name,sum(si.quantity) AS units_sold,sum(si.line_total_minor) AS revenue_minor FROM sale_items si JOIN sales s ON s.id=si.sale_id WHERE s.created_at>=datetime('now','-30 days') GROUP BY si.product_name ORDER BY units_sold DESC LIMIT 10").all().await?;
  let movements=db.prepare("SELECT p.name,m.quantity_delta,m.reason,m.created_at FROM inventory_movements m JOIN product_variants v ON v.id=m.variant_id JOIN products p ON p.id=v.product_id ORDER BY m.created_at DESC LIMIT 10").all().await?;
  let context=serde_json::json!({"dashboard":dashboard,"low_stock":low.results::<serde_json::Value>()?,"best_sellers_last_30_days":best.results::<serde_json::Value>()?,"recent_stock_movements":movements.results::<serde_json::Value>()?}).to_string();
  return match ai_answer(&env,question,&context).await?{Some(answer)=>reply(&serde_json::json!({"answer":answer}),200),None=>error("AI provider is not configured or is temporarily unavailable. Configure AI_API_KEY, AI_MODEL and the provider settings.",503)}
 }
 if path=="/api/products"&&method==Method::Get{
  let r=db.prepare("SELECT p.id product_id,p.name,p.description,c.name category_name,v.id variant_id,v.sku,v.size,v.colour,v.price_minor,v.quantity,v.low_stock_threshold,v.active,CASE WHEN p.image_key IS NULL THEN NULL ELSE '/api/images/'||p.image_key END AS image_url FROM products p JOIN product_variants v ON v.product_id=p.id LEFT JOIN categories c ON c.id=p.category_id WHERE p.active=1 AND v.active=1 ORDER BY p.name").all().await?;
  return reply(&serde_json::json!({"products":r.results::<serde_json::Value>()?}),200)
 }
 if path=="/api/sales"&&method==Method::Get{
  let r=db.prepare("SELECT s.id,s.receipt_number,s.total_minor,s.payment_method,s.created_at,u.email staff_email,c.name customer_name FROM sales s JOIN users u ON u.id=s.staff_id LEFT JOIN customers c ON c.id=s.customer_id ORDER BY s.created_at DESC LIMIT 100").all().await?;
  return reply(&serde_json::json!({"sales":r.results::<serde_json::Value>()?}),200)
 }
 if path=="/api/auth/logout"&&method==Method::Post{
  if let Some(t)=cookie(&req){let hashed=token_hash(&t);db.prepare("DELETE FROM sessions WHERE token_hash=?1").bind(&[hashed.into()])?.run().await?;}
  let mut r=Response::empty()?;r.headers_mut().set("Set-Cookie","tf_session=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0")?;return Ok(r)
 }
 error("Endpoint not implemented",404)
}