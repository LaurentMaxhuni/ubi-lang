"use client";

import { useRef, useState } from "react";
import Link from "next/link";
import { QRCodeSVG } from "qrcode.react";
import {
  ArrowRight, ArrowUp, ArrowLeftRight, Bell, BookOpen, CalendarDays,
  ChartNoAxesColumn, ChartPie, Check, ChevronRight, ChevronUp, CircleHelp,
  Clock, CreditCard, Ellipsis, FileChartColumn, FileText, Headphones, Landmark,
  MessageCircleDashed, Palette, Plus, RotateCw, Search, Settings, Shield,
  Target, UserRound, Wallet, X,
} from "lucide-react";

const menus = [
  ["Planning", ["Documents", FileText], ["Budget", Wallet], ["Reports", FileChartColumn], ["Goals", Target], ["Calendar", CalendarDays]],
  ["Support", ["Help Center", CircleHelp], ["Docs", BookOpen], ["Contact Us", Headphones], ["Status", Clock], ["Community", MessageCircleDashed]],
  ["Overview", ["Analytics", ChartNoAxesColumn], ["Transactions", ArrowLeftRight], ["Investments", ChartPie], ["Accounts", Landmark], ["Spending", Wallet]],
  ["Account", ["Profile", UserRound], ["Billing", CreditCard], ["Notifications", Bell], ["Security", Shield], ["Appearance", Palette]],
];
const history = [["Dec",70],["Jan",96],["Feb",79],["Mar",100],["Apr",66]];
const payments = [
  [Settings, "Change transfer limit", "Choose a maximum amount for each transfer."],
  [CalendarDays, "Scheduled transfers", "Review upcoming payments and dates."],
  [Clock, "Recurring card payments", "Check which payments repeat each month."],
];

function ControlCard() {
  const dialog = useRef(null);
  const [name,setName] = useState("");
  const [message,setMessage] = useState("");
  const [action,setAction] = useState("Button Group");
  const [variant,setVariant] = useState("");
  return <section className="tile control-card" aria-label="Component samples">
    <div className="button-line">{["Button","Secondary","Outline"].map((item,i) =>
      <button key={item} className={["solid","soft","bordered"][i]} aria-pressed={variant===item}
        onClick={()=>setVariant(variant===item?"":item)}>{item}{!i && (variant===item?<Check/>:<ArrowRight/>)}</button>
    )}</div>
    <label className="name-input"><input aria-label="Name" placeholder="Name" value={name} onChange={e=>setName(e.target.value)}/><Search/></label>
    <textarea aria-label="Message" placeholder="Message" rows="2" value={message} onChange={e=>setMessage(e.target.value)}/>
    <div className="split">
      <div className="button-line"><span className="chip solid">{variant||"Badge"}</span><span className="chip soft">Secondary</span></div>
      <div className="choices">
        <input type="radio" name="fruit" aria-label="Apple" defaultChecked/>
        <input type="radio" name="fruit" aria-label="Banana"/>
        <label><input type="checkbox" aria-label="Enable email alerts" defaultChecked/><Check/></label>
        <input role="switch" type="checkbox" aria-label="Enable compact notifications" defaultChecked/>
      </div>
    </div>
    <div className="split">
      <button className="bordered" onClick={()=>dialog.current.showModal()}>Alert Dialog</button>
      <div className="quick">
        <button className="bordered" onClick={()=>dialog.current.showModal()}>{action}</button>
        <details onBlur={e=>{if(!e.currentTarget.contains(e.relatedTarget))e.currentTarget.open=false}}
          onKeyDown={e=>{if(e.key==="Escape") e.currentTarget.open=false}}>
          <summary aria-label="Open quick actions"><ChevronUp/></summary>
          <div>{["Duplicate","Archive","Clear"].map(item=><button key={item} onClick={e=>{
            setAction(item); e.currentTarget.closest("details").open=false;
            if(item==="Clear"){setName("");setMessage("")}
          }}>{item}</button>)}</div>
        </details>
      </div>
    </div>
    <dialog ref={dialog} aria-labelledby="demo-title">
      <h2 id="demo-title">{action==="Button Group"?"Clear this form?":action+" this example?"}</h2>
      <p>This only changes the local preview.</p>
      <form method="dialog" className="button-line"><button className="bordered">Cancel</button>
        <button className="solid" onClick={()=>{
          if(action==="Duplicate") setMessage([message,message].join("\n"));
          else {setName("");setMessage("")}
          setAction("Button Group");
        }}>Continue</button>
      </form>
    </dialog>
  </section>;
}

function NavigationSamples() {
  const [selected,setSelected]=useState(["","","Analytics","Billing"]);
  return <div className="menu-samples">{menus.map(([title,...items],i)=>
    <section key={title} className="tile small-menu"><h3>{title}</h3>
      {items.map(([name,Icon])=><button key={name} aria-pressed={selected[i]===name}
        onClick={()=>setSelected(selected.map((value,j)=>j===i?name:value))}><Icon/>{name}</button>)}
    </section>)}</div>;
}

function Targets() {
  return <section className="tile stack"><div><h2>Savings Targets</h2><p>Follow this year’s milestones and see how much you’ve saved toward each goal.</p></div>
    {[["Retirement","420,000",65,"273,000"],["Real estate","85,000",32,"27,200"]].map(([label,amount,percent,total])=>
      <div className="inset" key={label}><small>{label}</small><strong className="amount">${amount}</strong>
        <progress aria-label={label} max="100" value={percent}/><div className="split"><span>{percent}% achieved</span><b>${total}</b></div></div>)}
    <p>Two goals are still in progress.</p>
  </section>;
}

function History() {
  const dialog=useRef(null);
  return <section className="tile stack">
    <div><h2>Contribution History</h2><p>Last 6 months of activity</p></div>
    <div className="bars" aria-label="Monthly contributions">{history.map(([month,value])=>
      <div key={month} title={month+" • $"+value*25}><i style={{height:value*1.76}}/><span>{month}</span></div>)}</div>
    <div className="two-up">
      <div className="inset"><small>Upcoming</small><h2>May 2024</h2><p>Scheduled</p></div>
      <div className="inset"><small>Savings plan</small><h2>Accelerated</h2><p>Recurring</p></div>
    </div>
    <button className="solid" onClick={()=>dialog.current.showModal()}>View Full Report</button>
    <dialog ref={dialog} aria-label="Full report"><h2>Contribution History</h2>
      {history.map(([month,value])=><p key={month} className="split">{month}<b>${(value*25).toLocaleString("en-US")}</b></p>)}
      <form method="dialog"><button className="solid">Close</button></form>
    </dialog>
  </section>;
}

function Income() {
  const [open,setOpen]=useState(true);
  return <>
    <section className="tile stack balance">
      <div><span>Claimable Balance</span><strong className="amount">$1,211.29</strong><span className="chip pending">Pending Setup</span></div>
      <div className="inset">
        <div className="split">Net Royalties<b>$1,248.75</b></div>
        <div className="split">Processing Fee<b>-$37.46</b></div>
        <div className="split">Total Ready to Claim<b>$1,211.29 USD</b></div>
      </div>
      <p>Connect a bank to receive eligible balances over $10 on the 15th of each month.</p>
    </section>
    {open && <section className="tile stack">
      <div><button className="dismiss soft" aria-label="Dismiss dividend income" onClick={()=>setOpen(false)}><X/></button>
      <h2>Q2 Dividend Income</h2><p>Quarterly payouts from your portfolio holdings.</p></div>
      {["Vanguard","S&P 500 VOO","Apple AAPL","Realty Income"].map((name,i)=>
        <div className="inset split" key={name}><div><b>{name}</b><p>{[450,112,85,320][i]} Shares</p></div>
          <div className="spark">{[18,22,21,32].map((n,j)=><i key={j} style={{height:n+(j===i?10:0)}}/>)}</div>
        </div>)}
    </section>}
  </>;
}

function Goal() {
  const [goal,setGoal]=useState("");
  const [amount,setAmount]=useState(2500);
  const [shown,setShown]=useState(true);
  const [saved,setSaved]=useState(false);
  return <>
    <form className="tile stack" onSubmit={e=>{e.preventDefault();setGoal(e.currentTarget.elements.goal.value)}} onReset={()=>setGoal("")}>
      <div><h2>Set a new milestone</h2><p>Define your financial target and we’ll help you pace your savings.</p></div>
      <label>Goal Name<input name="goal" placeholder="e.g. New Car, Home Downpayment" required/></label>
      <div className="two-up"><label>Target Amount<input defaultValue="$15,000" required/></label><label>Target Date<input defaultValue="Dec 2025" required/></label></div>
      <div className="actions"><button className="solid">{goal?"Created "+goal:"Create Goal"}</button><button type="reset" className="bordered">Cancel</button></div>
    </form>
    {shown && <form className="tile stack" onChange={()=>setSaved(false)} onSubmit={e=>{e.preventDefault();setSaved(true)}}>
      <div><button type="button" className="dismiss soft" aria-label="Dismiss payout threshold" onClick={()=>setShown(false)}><X/></button>
        <h2>Payout Threshold</h2><p>Set the minimum balance for a payout.</p></div>
      <label>Preferred Currency<select><option>USD — United States Dollar</option><option>EUR — Euro</option></select></label>
      <label>Minimum Payout Amount<output>{amount.toFixed(2)}</output><input type="range" value={amount} min="50" max="10000" step="50" onChange={e=>setAmount(+e.target.value)}/></label>
      <label>Notes<textarea rows={2}/></label><button className="solid">{saved?"Saved":"Save Threshold"}</button>
    </form>}
    <section className="tile stack"><div><h2>Account Access</h2><p>Test the sign-in fields with example values.</p></div>
      <label>Email Address<input readOnly value="demo@example.com"/></label>
      <label>Current Password<input readOnly type="password" value="example"/></label>
      <Link href="/docs/components/password-input" className="solid">Update Security</Link>
      <h2>Danger Zone</h2><p>Archive account and remove access.</p>
    </section>
  </>;
}

function Chat() {
  const [sent,setSent]=useState(false);
  const [attached,setAttached]=useState(false);
  return <section className="tile conversation">
    <div><button className="dismiss bordered" aria-label="Reset conversation" onClick={()=>{setSent(false);setAttached(false)}}><RotateCw/></button>
      <h2>New Chat</h2><p>How can I help you today?</p></div>
    <div className="thread" aria-live="polite">{sent?<><p>How can I keep the thread steady as replies arrive?</p><h2>Anchor the last visible message.</h2><p>Follow new messages only while the reader is at the bottom.</p></>:<>
      <span className="soft"><MessageCircleDashed/></span><h2>Morning, Ubi!</h2><p>What are we working on today? Press send to start a new conversation</p></>}</div>
    <div className="composer soft">
      <div>{sent?"Example conversation complete. Reset to try again.":attached?"thread.ubi attached":"I’m building a chat for our app and the scroll behavior is driving me nuts. Every time the AI streams a reply the page jumps."}</div>
      <div className="split"><button aria-label="Attach sample file" aria-pressed={attached} className="bordered" onClick={()=>setAttached(!attached)}>{attached?<Check/>:<Plus/>}</button>
        <button className="solid" aria-label="Send" disabled={sent} onClick={()=>setSent(true)}><ArrowUp/></button></div>
    </div>
  </section>;
}

function Device() {
  return <>
    <section className="tile device">
      <QRCodeSVG value="https://github.com/LaurentMaxhuni/ubi-lang" size={192} level="L" marginSize={2} title="Ubi repository QR code"/>
      <h2>Scan to open on your mobile device</h2><p>Open the Ubi repository on your phone to browse the source.</p>
    </section>
    <Chat/>
    <section className="tile stack">
      <div className="crumbs"><Link href="/">Home</Link><ChevronRight/><Link href="/docs"><Ellipsis aria-label="Documentation"/></Link><ChevronRight/>Payments</div>
      {payments.map(([Icon,name,body],i)=><Link key={name} href={"/docs/components/"+["slider","timeline","switch"][i]} className="inset payment">
        <Icon/><div><b>{name}</b><p>{body}</p></div><ChevronRight/></Link>)}
    </section>
  </>;
}

function Extra() {
  const [saved,setSaved]=useState(false);
  return <>
    <section className="tile stack"><h2>Distribute Track</h2><p>Prepare a track for release on streaming services.</p><Link className="solid" href="/docs/components/release-banner">Create Release</Link></section>
    <section className="tile stack"><h2>Analytics</h2><strong className="amount">418.2K</strong><p>Visitors +10%</p><Link className="bordered" href="/docs/components/metric-tile">View Analytics</Link></section>
    <form className="tile stack" onChange={()=>setSaved(false)} onSubmit={e=>{e.preventDefault();setSaved(true)}}>
      <h2>Notifications</h2><p>Choose your email and push alerts.</p>
      {["Transaction alerts","Security alerts","Goal milestones","Market updates"].map((name,i)=><label className="split" key={name}>{name}<input defaultChecked={i<2} role="switch" type="checkbox"/></label>)}
      <button className="solid">{saved?"Saved":"Save Preferences"}</button>
    </form>
    <section className="tile stack"><h2>Power Usage</h2><p>Whole Home</p><progress value={65} max={100} aria-label="Power usage"/></section>
  </>;
}

export default function Dashboard() {
  return <section className="sample-board" aria-label="Interactive component examples">
    <div className="sample-columns">
      <div><ControlCard/><NavigationSamples/><Targets/></div>
      <div><History/><Income/></div>
      <div><Goal/></div>
      <div><Device/></div>
      <div><Extra/></div>
    </div>
  </section>;
}
