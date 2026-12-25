<?php

declare(strict_types=1);

namespace App\Lint;

use Carbon\Carbon;
use Carbon\CarbonImmutable;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GivenDateWorkflow
{
    private const DAY = '2024-03-01';

    private string $endsAt = '';

    #[WorkflowMethod]
    public function run(string $startsAt, array $period)
    {
        $this->endsAt = $period['endsAt'];
        $text = $startsAt;

        return [
            new \DateTimeImmutable($this->endsAt),
            new \DateTime($startsAt),
            new \DateTimeImmutable(datetime: $text),
            new \DateTimeImmutable(...$period),
            date_create($startsAt),
            date_create_immutable($period['startsAt']),
            strtotime($this->endsAt),
            Carbon::parse($startsAt),
            new Carbon($this->endsAt),
            new CarbonImmutable($startsAt),
            new \DateTimeImmutable(self::DAY),
            new \DateTimeImmutable('2024-01-01'),
            new \DateTime('1 March 2024 12:00'),
            new \DateTime('last day of 2024-02-01'),
            date_create('20240101T120000'),
            strtotime('01.03.2024'),
            Carbon::parse('2024-01-01 +1 day'),
        ];
    }
}
