<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SuppliedDefault
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->stamp(new \DateTimeImmutable('@0'));
    }

    private function stamp(\DateTimeImmutable $date = new \DateTimeImmutable())
    {
        return $date->format('U');
    }
}
