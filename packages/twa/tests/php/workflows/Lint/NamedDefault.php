<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedDefault
{
    #[WorkflowMethod]
    public function run()
    {
        $this->stamp(second: new \DateTimeImmutable('@0'), first: new \DateTime('@0'));
        return $this->stamp(second: new \DateTimeImmutable('@0'));
    }

    private function stamp(\DateTime $first = new \DateTime(), \DateTimeImmutable $second = new \DateTimeImmutable())
    {
        return $first;
    }
}
