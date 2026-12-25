<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownListElementWorkflow
{
    private array $numbers = [];

    #[WorkflowMethod]
    public function run($value): string
    {
        $this->numbers[] = $value;

        return $this->numbers[0] === 2 ? 'two' : 'other';
    }
}
