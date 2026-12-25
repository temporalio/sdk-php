<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownDate
{
    #[WorkflowMethod]
    public function run(string $input)
    {
        new \DateTimeImmutable('first day of february');
        new \DateTime('2024-01-01');
        date_create($input);
        date_create_immutable('2024-01-01 12:00:00');
        new \DateTime('2024-01-01 12:00:00', new \DateTimeZone('UTC'));
        new \DateTimeImmutable('2024-01-01T12:00:00+00:00');
        date_create('@0');
    }
}
