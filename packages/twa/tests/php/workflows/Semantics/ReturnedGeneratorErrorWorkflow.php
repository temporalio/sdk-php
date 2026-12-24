<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedGeneratorErrorWorkflow
{
    #[WorkflowMethod('ReturnedGeneratorError')]
    public function run(bool $isFirst)
    {
        return $this->work($isFirst);
    }

    private function work(bool $isFirst): \Generator
    {
        if ($isFirst) {
            throw new \TypeError('first');
        }
        yield Workflow::timer(1);

        throw new \TypeError('later');
    }
}
