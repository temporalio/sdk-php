<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CompleteFormat
{
    #[WorkflowMethod]
    public function run()
    {
        return \DateTimeImmutable::createFromFormat('Y-m-d H:i:s P', '2000-01-01 12:00:00 +00:00');
    }
}
