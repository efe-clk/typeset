// A small quiz: a Preact component as an island.
import { useState } from "preact/hooks";
import { mount } from "typeset/islands/preact";

interface Question {
  text: string;
  answers: string[];
  /** The place of the right answer, from 0. */
  right: number;
}

function Quiz({ questions }: { questions: Question[] }) {
  const [given, setGiven] = useState<(number | undefined)[]>([]);
  const score = questions.filter((question, i) => given[i] === question.right).length;
  return (
    <form>
      {questions.map((question, i) => (
        <fieldset key={question.text}>
          <legend>{question.text}</legend>
          {question.answers.map((answer, j) => (
            <label key={answer}>
              <input
                type="radio"
                name={`question-${i}`}
                checked={given[i] === j}
                onChange={() => setGiven(questions.map((_, k) => (k === i ? j : given[k])))}
              />{" "}
              {answer}
            </label>
          ))}
        </fieldset>
      ))}
      <p role="status">
        {score} / {questions.length} doğru
      </p>
    </form>
  );
}

export default mount(Quiz);
