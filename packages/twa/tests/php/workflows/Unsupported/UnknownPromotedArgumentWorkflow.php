<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class PromotedCount
{
    public function __construct(
        public readonly int $number,
    ) {
    }
}

#[WorkflowInterface]
final class UnknownPromotedArgumentWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        $count = new PromotedCount($value);

        return $count->number === 2 ? 'two' : 'other';
    }
}
