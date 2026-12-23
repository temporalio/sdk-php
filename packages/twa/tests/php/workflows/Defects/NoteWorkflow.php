<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NoteWorkflow
{
    private ?string $note;
    private int $count;
    private array $marks;
    private readonly int $code;
    private ActivityProxy|Counter $counter;

    public function __construct()
    {
        $this->code = 7;
        $this->counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $seen = [isset($this->note), $this->note ?? 'none', empty($this->note)];
        $this->note = 'set';
        $seen[] = $this->note;
        $seen[] = $this->code;
        $this->marks['a'] = 1;
        $seen[] = $this->marks;
        yield $this->counter->record($seen);

        return $this->count;
    }
}
