<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Journal
{
    private array $names = [];

    public function note(string $name, ValuesInterface $values): void
    {
        $this->names[] = $name;
    }

    public function noted(): \Closure
    {
        return function (string $name, ValuesInterface $values): int {
            $this->names[] = $name;

            return \count($this->names);
        };
    }

    public function close(int $amount): void {}

    public function names(): array
    {
        return $this->names;
    }
}

#[WorkflowInterface]
final class HeldHandlerWorkflow
{
    #[WorkflowMethod('HeldHandler')]
    public function run()
    {
        $journal = new Journal();
        $note = $journal->note(...);
        $noted = $journal->noted();
        $close = $journal->close(...);
        Workflow::registerDynamicSignal($note);
        Workflow::registerDynamicUpdate($noted);
        Workflow::registerUpdate('close', $close);
        yield Workflow::timer(5);

        return $journal->names();
    }
}
