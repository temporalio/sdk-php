<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FormattedTextWorkflow
{
    #[WorkflowMethod('FormattedText')]
    public function run(int $size)
    {
        yield Workflow::timer(1);

        return [$this->format('%s items', $size), $this->format('done')];
    }

    private function format(string $message, ...$values): string
    {
        return sprintf($message, ...$values);
    }
}
