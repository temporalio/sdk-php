<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosurePropertyWorkflow
{
    private $format;

    #[WorkflowMethod('ClosureProperty')]
    public function run(string $name)
    {
        $this->format = fn (string $who): string => "Hi {$who}";

        return yield from $this->greet($name);
    }

    private function greet(string $name): \Generator
    {
        yield Workflow::timer(1);

        return ($this->format)($name);
    }
}
