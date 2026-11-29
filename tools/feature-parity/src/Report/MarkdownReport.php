<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Report;

use Temporal\FeatureParity\Analysis\Status;
use Temporal\FeatureParity\Parity\Gap;
use Temporal\FeatureParity\Spec\ItemKind;

final class MarkdownReport
{
    public function render(string $specName, array $revisions, array $items, array $columns, array $gaps): string
    {
        $sdks = \array_keys($columns);
        $out = "# Feature parity against $specName\n\n";
        foreach ($revisions as $label => $revision) {
            $out .= "- $label: `$revision`\n";
        }
        $out .= "\nCell: covered/scored, `~` weak (accessor found, owner type not in the same function), "
            . "`engine` worker-side items that the core or RoadRunner engine handles (not scored).\n\n";
        $out .= '| kind | ' . \implode(' | ', $sdks) . " |\n|---|" . \str_repeat('---|', \count($sdks)) . "\n";
        foreach (ItemKind::cases() as $kind) {
            $cells = \array_map(fn(string $sdk): string => $this->summaryCell($kind, $items, $columns[$sdk]), $sdks);
            $out .= "| {$kind->value} | " . \implode(' | ', $cells) . " |\n";
        }

        foreach ($sdks as $sdk) {
            $out .= "\n## Gaps in $sdk\n\nSpec items that $sdk does not use (`~` weak), when another SDK uses them "
                . "or when $sdk uses other members of the same message or enum.\n";
            $sections = [];
            foreach ($gaps[$sdk] as $gap) {
                $title = $gap->kind->value . ', ' . ($gap->usedBy === [] ? 'used by no SDK' : 'used by another SDK');
                $sections[$title][] = $this->line($gap);
            }
            foreach ($sections as $title => $lines) {
                $out .= "\n### $title (" . \count($lines) . ")\n\n" . \implode("\n", $lines) . "\n";
            }
        }

        return $out;
    }

    private function summaryCell(ItemKind $kind, array $items, array $column): string
    {
        $counts = [];
        foreach (Status::cases() as $status) {
            $counts[$status->value] = 0;
        }
        foreach ($items as $item) {
            if ($item->kind() === $kind) {
                ++$counts[$column[$item->id]->value];
            }
        }
        $scored = $counts['covered'] + $counts['weak'] + $counts['missing'];

        return "{$counts['covered']}/$scored ~{$counts['weak']} engine {$counts['engine']}";
    }

    private function line(Gap $gap): string
    {
        $usedBy = \implode(', ', $gap->usedBy);
        if ($gap->collapsedCount !== null) {
            return "- `{$gap->id}` (all {$gap->collapsedCount} unused): $usedBy";
        }
        $weak = $gap->weak ? ' ~' : '';

        return $gap->usedBy === [] ? "- `{$gap->id}`$weak" : "- `{$gap->id}`$weak: $usedBy";
    }
}
