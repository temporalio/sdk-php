<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RelativeDate
{
    #[WorkflowMethod]
    public function run()
    {
        new \DateTime('next Monday');
        new \DateTimeImmutable('+1 day');
        new \DateTime('11:20');
    }
}
